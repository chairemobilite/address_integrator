import React from 'react';
import type { Feature, FeatureCollection, Point } from 'geojson';
import { useTranslation } from 'react-i18next';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';

import { request } from '../socket.js';
import OsmEditConfirmation, { OsmLink, useCheckedIds } from './OsmEditConfirmation.js';
import { osmNodesToAdd } from './osmNodesToAdd.js';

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
    /** Addresses left out by the api-server, not on their doors, e.g. `12 Chemin Head` */
    not_on_door: string[];
    /** Whether the OSM elements around the addresses were downloaded again */
    is_downloaded: boolean;
};

type Props = {
    municipalityCode: number;
    /** Addresses of the municipality in the map view, undefined below the minimum zoom */
    addresses?: FeatureCollection;
    /** Whether the map moved since `addresses` were loaded: they are not sent until those of its view are loaded */
    isViewLoading: boolean;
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
 * `osmNodesToAdd`) on the point of a property registry unit placed by hand on their door: they are first listed, all
 * checked, or only counted from `MIN_UNLISTED_ADDRESSES`, the list following the map until it is sent. The api-server
 * leaves out those added in OSM since its last download, and those no longer on their door, listed after.
 * @param props.municipalityCode Code of the municipality
 * @param props.addresses Addresses of the municipality in the map view
 * @param props.isViewLoading Whether the map moved since the addresses were loaded
 * @param props.onSaved Called once the addresses are in OSM
 * @param props.onError Called with the server error message
 */
const OsmMissingAddresses = ({
    municipalityCode,
    addresses,
    isViewLoading,
    onSaved,
    onError,
}: Props): React.JSX.Element => {
    const { t } = useTranslation();
    // OSM page where the user authorizes the edits, null once authorized, undefined while the list is closed
    const [authorizationUrl, setAuthorizationUrl] = React.useState<string | null>();
    const { nodes, skipped } = React.useMemo(
        () => osmNodesToAdd(addresses, { placedOnly: true }),
        [addresses]
    );
    // The address and tags of a node are its id: they are those of a single node (see `osmNodesToAdd`)
    const { checkedIds, onCheck, checkAll } = useCheckedIds(nodes.features.map(describeNode));
    const [isWorking, setIsWorking] = React.useState(false);
    const [saved, setSaved] = React.useState<AddedAddresses>();

    const list = () => {
        setIsWorking(true);
        setSaved(undefined);
        checkAll();
        request<string | null>('osm.authorizationUrl', undefined)
            .then(setAuthorizationUrl)
            .catch((e: Error) => onError(e.message))
            .finally(() => setIsWorking(false));
    };

    const save = () => {
        setIsWorking(true);
        request<AddedAddresses>('osm.addAddresses', {
            municipalityCode,
            nodes: nodes.features
                .filter((node) => checkedIds.has(describeNode(node)))
                .map(({ geometry, properties }) => ({
                    lon: geometry.coordinates[0],
                    lat: geometry.coordinates[1],
                    tags: properties,
                })),
        })
            .then((result) => {
                setAuthorizationUrl(undefined);
                setSaved(result);
                onSaved();
            })
            .catch((e: Error) => onError(e.message))
            .finally(() => setIsWorking(false));
    };

    if (authorizationUrl === undefined) {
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
                {saved && saved.not_on_door.length > 0 && (
                    <p className="error">
                        {t('osmMissingAddresses.notOnDoor', {
                            list: saved.not_on_door.join(', '),
                        })}
                    </p>
                )}
                {saved?.is_downloaded === false && (
                    <p className="error">{t('osmMissingAddresses.notDownloaded')}</p>
                )}
            </>
        );
    }
    const count = nodes.features.length;
    const summary = () => {
        if (count === 0) {
            return t('osmMissingAddresses.none');
        }
        return count >= MIN_UNLISTED_ADDRESSES
            ? t('osmMissingAddresses.toAdd', { count })
            : undefined;
    };
    // To add by hand on an entrance of their OSM building
    const onEntrance = (addresses?.features ?? []).filter(
        ({ properties }) =>
            properties?.combinee && properties.osm === 'absente' && properties.ajout_osm === 'porte'
    ).length;
    // Told apart, as an error: to add by hand on their own doors
    const {
        plusieurs_rues: onSeveralStreets,
        point_hors_role: notOnUnitPoint,
        ...otherSkipped
    } = skipped;
    const leftOut = onEntrance + Object.values(otherSkipped).reduce((sum, count) => sum + count, 0);
    return (
        <OsmEditConfirmation
            edits={nodes.features.map(describeNode).map((label) => ({ id: label, label }))}
            checkedIds={checkedIds}
            onCheck={onCheck}
            summary={summary()}
            saveLabel={t('osmMissingAddressTags.save', { count: checkedIds.size })}
            authorizationUrl={authorizationUrl}
            isWorking={isWorking}
            isViewLoading={isViewLoading}
            onSave={save}
            onCancel={() => setAuthorizationUrl(undefined)}
        >
            {onSeveralStreets > 0 && (
                <p className="error">
                    {t('osmMissingAddresses.onSeveralStreets', { count: onSeveralStreets })}
                </p>
            )}
            {notOnUnitPoint > 0 && (
                <p className="error">
                    {t('osmMissingAddresses.notOnUnitPoint', { count: notOnUnitPoint })}
                </p>
            )}
            {leftOut > 0 && (
                <p>
                    {t('osmMissingAddresses.leftOut', {
                        toPlace: skipped.a_placer,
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
