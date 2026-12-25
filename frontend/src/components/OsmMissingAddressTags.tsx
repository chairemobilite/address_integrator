import React from 'react';
import type { FeatureCollection } from 'geojson';
import { useTranslation } from 'react-i18next';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';

import { request } from '../socket.js';
import OsmEditConfirmation, { OsmLink, useCheckedIds } from './OsmEditConfirmation.js';
import { elementsToComplete, type MissingAddressTags } from './elementsToComplete.js';

/** Result of `osm.addMissingAddressTags` (`AddedAddressTags` in
 * rust/backend/src/db/openstreetmap/address_tags.rs) */
type AddedAddressTags = {
    /** Id of the changeset, null when there was nothing to send */
    changeset_id: number | null;
    /** Number of elements sent */
    added: number;
    skipped: { osm_id: string; reason: 'deleted' | 'address_changed' | 'other_value' }[];
};

type Props = {
    /** Addresses of the municipality in the map view, undefined below the minimum zoom */
    addresses?: FeatureCollection;
    /** Whether the map moved since `addresses` were loaded: nothing is sent until those of its view are loaded */
    isViewLoading: boolean;
    /** Called once the tags are in OSM, to compare the addresses again */
    onSaved: () => void;
    onError: (message: string) => void;
};

/** Tags to add, e.g. `addr:postcode=G4T 1A1, addr:city=Fatima` */
const describeTags = ({ postcode, city, suburb, borough }: MissingAddressTags): string =>
    [
        postcode && `addr:postcode=${postcode}`,
        city && `addr:city=${city}`,
        suburb && `addr:suburb=${suburb}`,
        borough && `addr:borough=${borough}`,
    ]
        .filter(Boolean)
        .join(', ');

/**
 * Button adding in OSM the missing `addr:postcode`, `addr:city`, `addr:suburb` and `addr:borough` of the OSM
 * addresses of the map view and of the other OSM elements with the same addresses (see `elementsToComplete`): the
 * elements are listed first, all checked, each with a checkbox and one for all of them, the list following the map,
 * then the checked ones are sent in one changeset. Those the api-server left out are then listed with the reason.
 * Until the user authorized the OSM edits, a link to the OSM page authorizing them is shown instead of the button
 * sending them.
 * @param props.addresses Addresses of the municipality in the map view
 * @param props.isViewLoading Whether the map moved since the addresses were loaded
 * @param props.onSaved Called once the tags are in OSM
 * @param props.onError Called with the server error message
 */
const OsmMissingAddressTags = ({
    addresses,
    isViewLoading,
    onSaved,
    onError,
}: Props): React.JSX.Element => {
    const { t } = useTranslation();
    // OSM page where the user authorizes the edits, null once authorized, undefined while the list is closed
    const [authorizationUrl, setAuthorizationUrl] = React.useState<string | null>();
    const { elements, leftOut } = React.useMemo(() => elementsToComplete(addresses), [addresses]);
    const { checkedIds, onCheck, checkAll } = useCheckedIds(elements.map(({ osmId }) => osmId));
    const [isWorking, setIsWorking] = React.useState(false);
    const [saved, setSaved] = React.useState<AddedAddressTags>();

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
        request<AddedAddressTags>(
            'osm.addMissingAddressTags',
            elements
                .filter(({ osmId }) => checkedIds.has(osmId))
                .map(({ osmId, postcode, city, suburb, borough }) => ({
                    osmId,
                    postcode,
                    city,
                    suburb,
                    borough,
                }))
        )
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
                    title={t('osmMissingAddressTags.listTitle')}
                    disabled={isWorking || addresses === undefined}
                    onClick={list}
                >
                    {t('osmMissingAddressTags.list')}
                </WaButton>
                {saved && (
                    <p>
                        {saved.changeset_id === null ? (
                            t('osmMissingAddressTags.nothingSent')
                        ) : (
                            <>
                                {t('osmMissingAddressTags.saved', { count: saved.added })}{' '}
                                <OsmLink path={`changeset/${saved.changeset_id}`} />
                            </>
                        )}
                    </p>
                )}
                {saved?.skipped.map(({ osm_id, reason }) => (
                    <p key={osm_id} className="error">
                        <OsmLink path={osm_id} />: {t(`osmMissingAddressTags.skipped.${reason}`)}
                    </p>
                ))}
            </>
        );
    }
    return (
        <OsmEditConfirmation
            edits={elements.map((element) => ({
                id: element.osmId,
                label:
                    `${element.labels.join(', ')}: ${describeTags(element)}` +
                    (element.otherStreet !== null
                        ? ` ${t('osmMissingAddressTags.otherStreet', { street: element.otherStreet })}`
                        : ''),
                osmPath: element.osmId,
            }))}
            checkedIds={checkedIds}
            onCheck={onCheck}
            summary={elements.length === 0 ? t('osmMissingAddressTags.none') : undefined}
            saveLabel={t('osmMissingAddressTags.save', { count: checkedIds.size })}
            authorizationUrl={authorizationUrl}
            isWorking={isWorking}
            isViewLoading={isViewLoading}
            onSave={save}
            onCancel={() => setAuthorizationUrl(undefined)}
        >
            {leftOut > 0 && <p>{t('osmMissingAddressTags.leftOut', { count: leftOut })}</p>}
        </OsmEditConfirmation>
    );
};

export default OsmMissingAddressTags;
