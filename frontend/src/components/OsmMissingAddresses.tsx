import React from 'react';
import type { Feature, FeatureCollection, Point } from 'geojson';
import { useTranslation } from 'react-i18next';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';

import { request } from '../socket.js';
import OsmEditConfirmation, { OsmLink } from './OsmEditConfirmation.js';
import { osmNodesToAdd, type OsmNodesToAdd } from './osmNodesToAdd.js';

/** Number of addresses from which only their number is shown, not the list: chosen by us, a longer one is not read */
export const MIN_UNLISTED_ADDRESSES = 50;

/** Result of `osm.addAddresses` (`AddedAddresses` in rust/backend/src/api/openstreetmap.rs) */
type AddedAddresses = {
    /** Id of the changeset, null when there was nothing to send */
    changeset_id: number | null;
    /** Number of nodes sent */
    added: number;
    /** Addresses left out, already in OSM, e.g. `12 Chemin Head` */
    already_in_osm: string[];
    /** Whether the OSM elements around the addresses were downloaded again */
    is_downloaded: boolean;
};

/** Addresses to add when the button was clicked, whatever the map view since */
type Listed = {
    nodes: Feature<Point>[];
    skipped: OsmNodesToAdd['skipped'];
    /** Number of addresses to add by hand on an entrance of their OSM building (`ajout_osm` = `porte`) */
    onEntrance: number;
    /** OSM page where the user authorizes the edits, null once authorized */
    authorizationUrl: string | null;
};

type Props = {
    municipalityCode: number;
    /** Addresses of the municipality in the map view, undefined below the minimum zoom */
    addresses?: FeatureCollection;
    /** Called once the addresses are in OSM, to compare them again */
    onSaved: () => void;
    onError: (message: string) => void;
};

/** Address and its other tags, e.g. `12 Chemin Head: addr:city=Grosse-Île, addr:postcode=G4T 6A6` */
const describeNode = ({ properties }: Feature<Point>): string => {
    const {
        'addr:housenumber': housenumber,
        'addr:street': street,
        ...others
    } = properties as Record<string, string>;
    const tags = Object.entries(others).map(([key, value]) => `${key}=${value}`);
    return `${housenumber} ${street}: ${tags.join(', ')}`;
};

/**
 * Button adding in OSM, as nodes in one changeset, the addresses of the map view missing from it (see
 * `osmNodesToAdd`): they are first listed, all checked, or only counted from `MIN_UNLISTED_ADDRESSES`. The api-server
 * leaves out those added in OSM since its last download, listed after.
 * @param props.municipalityCode Code of the municipality
 * @param props.addresses Addresses of the municipality in the map view
 * @param props.onSaved Called once the addresses are in OSM
 * @param props.onError Called with the server error message
 */
const OsmMissingAddresses = ({
    municipalityCode,
    addresses,
    onSaved,
    onError,
}: Props): React.JSX.Element => {
    const { t } = useTranslation();
    const [listed, setListed] = React.useState<Listed>();
    const [checkedIds, setCheckedIds] = React.useState<ReadonlySet<string>>(new Set());
    const [isWorking, setIsWorking] = React.useState(false);
    const [saved, setSaved] = React.useState<AddedAddresses>();

    const list = () => {
        const { nodes, skipped } = osmNodesToAdd(addresses);
        const onEntrance = (addresses?.features ?? []).filter(
            ({ properties }) =>
                properties?.combinee &&
                properties.osm === 'absente' &&
                properties.ajout_osm === 'porte'
        ).length;
        setIsWorking(true);
        setSaved(undefined);
        request<string | null>('osm.authorizationUrl', undefined)
            .then((authorizationUrl) => {
                setListed({ nodes: nodes.features, skipped, onEntrance, authorizationUrl });
                setCheckedIds(new Set(nodes.features.map((_, index) => String(index))));
            })
            .catch((e: Error) => onError(e.message))
            .finally(() => setIsWorking(false));
    };

    const save = (nodes: Feature<Point>[]) => {
        setIsWorking(true);
        request<AddedAddresses>('osm.addAddresses', {
            municipalityCode,
            nodes: nodes
                .filter((_, index) => checkedIds.has(String(index)))
                .map(({ geometry, properties }) => ({
                    lon: geometry.coordinates[0],
                    lat: geometry.coordinates[1],
                    tags: properties,
                })),
        })
            .then((result) => {
                setListed(undefined);
                setSaved(result);
                onSaved();
            })
            .catch((e: Error) => onError(e.message))
            .finally(() => setIsWorking(false));
    };

    if (listed === undefined) {
        return (
            <>
                <WaButton
                    size="s"
                    appearance="outlined"
                    title={t('osmMissingAddresses.listTitle')}
                    disabled={isWorking || addresses === undefined}
                    onClick={list}
                >
                    {t('osmMissingAddresses.list')}
                </WaButton>
                {saved && (
                    <p>
                        {saved.changeset_id === null ? (
                            t('osmMissingAddressTags.nothingSent')
                        ) : (
                            <>
                                {t('osmMissingAddresses.saved', { count: saved.added })}{' '}
                                <OsmLink path={`changeset/${saved.changeset_id}`} />
                            </>
                        )}
                    </p>
                )}
                {saved && saved.already_in_osm.length > 0 && (
                    <p>
                        {t('osmMissingAddresses.alreadyInOsm', {
                            list: saved.already_in_osm.join(', '),
                        })}
                    </p>
                )}
                {saved?.is_downloaded === false && (
                    <p className="error">{t('osmMissingAddresses.notDownloaded')}</p>
                )}
            </>
        );
    }
    const { nodes, skipped, onEntrance, authorizationUrl } = listed;
    const summary = () => {
        if (nodes.length === 0) {
            return t('osmMissingAddresses.none');
        }
        return nodes.length >= MIN_UNLISTED_ADDRESSES
            ? t('osmMissingAddresses.toAdd', { count: nodes.length })
            : undefined;
    };
    const leftOut = onEntrance + Object.values(skipped).reduce((sum, count) => sum + count, 0);
    return (
        <OsmEditConfirmation
            edits={nodes.map((node, index) => ({ id: String(index), label: describeNode(node) }))}
            checkedIds={checkedIds}
            onCheck={setCheckedIds}
            summary={summary()}
            saveLabel={t('osmMissingAddressTags.save', { count: checkedIds.size })}
            authorizationUrl={authorizationUrl}
            isWorking={isWorking}
            onSave={() => save(nodes)}
            onCancel={() => setListed(undefined)}
        >
            {leftOut > 0 && (
                <p>
                    {t('osmMissingAddresses.leftOut', {
                        onEntrance,
                        noPostcode: skipped.sans_code_postal,
                        severalPostcodes: skipped.plusieurs_codes_postaux,
                        cityToChoose: skipped.ville_a_choisir,
                        severalPoints: skipped.plusieurs_points,
                        distinctDoors: skipped.portes_distinctes,
                        listTooLong: skipped.liste_trop_longue,
                    })}
                </p>
            )}
        </OsmEditConfirmation>
    );
};

export default OsmMissingAddresses;
