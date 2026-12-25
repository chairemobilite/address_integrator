import React from 'react';
import type { FeatureCollection } from 'geojson';
import { useTranslation } from 'react-i18next';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';

import { request } from '../socket.js';
import OsmEditConfirmation, { OsmLink } from './OsmEditConfirmation.js';
import {
    elementsToComplete,
    type ElementToComplete,
    type MissingAddressTags,
} from './elementsToComplete.js';

/** Result of `osm.addMissingAddressTags` (`AddedAddressTags` in
 * rust/backend/src/db/openstreetmap/address_tags.rs) */
type AddedAddressTags = {
    /** Id of the changeset, null when there was nothing to send */
    changeset_id: number | null;
    /** Number of elements sent */
    added: number;
    skipped: { osm_id: string; reason: 'deleted' | 'address_changed' | 'other_value' }[];
};

/** Elements listed when the button was clicked, whatever the map view since */
type Listed = {
    elements: ElementToComplete[];
    leftOut: number;
    /** OSM page where the user authorizes the edits, null once authorized */
    authorizationUrl: string | null;
};

type Props = {
    /** Addresses of the municipality in the map view, undefined below the minimum zoom */
    addresses?: FeatureCollection;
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
 * elements are listed first, all checked, each with a checkbox and one for all of them, then the checked ones are sent
 * in one changeset. Those the api-server left out are then listed with the reason. Until the user authorized the OSM
 * edits, a link to the OSM page authorizing them is shown instead of the button sending them.
 * @param props.addresses Addresses of the municipality in the map view
 * @param props.onSaved Called once the tags are in OSM
 * @param props.onError Called with the server error message
 */
const OsmMissingAddressTags = ({ addresses, onSaved, onError }: Props): React.JSX.Element => {
    const { t } = useTranslation();
    const [listed, setListed] = React.useState<Listed>();
    const [checkedIds, setCheckedIds] = React.useState<ReadonlySet<string>>(new Set());
    const [isWorking, setIsWorking] = React.useState(false);
    const [saved, setSaved] = React.useState<AddedAddressTags>();

    const list = () => {
        const { elements, leftOut } = elementsToComplete(addresses);
        setIsWorking(true);
        setSaved(undefined);
        request<string | null>('osm.authorizationUrl', undefined)
            .then((authorizationUrl) => {
                setListed({ elements, leftOut, authorizationUrl });
                setCheckedIds(new Set(elements.map(({ osmId }) => osmId)));
            })
            .catch((e: Error) => onError(e.message))
            .finally(() => setIsWorking(false));
    };

    const save = (elements: ElementToComplete[]) => {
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
    const { elements, leftOut, authorizationUrl } = listed;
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
            onCheck={setCheckedIds}
            summary={elements.length === 0 ? t('osmMissingAddressTags.none') : undefined}
            saveLabel={t('osmMissingAddressTags.save', { count: checkedIds.size })}
            authorizationUrl={authorizationUrl}
            isWorking={isWorking}
            onSave={() => save(elements)}
            onCancel={() => setListed(undefined)}
        >
            {leftOut > 0 && <p>{t('osmMissingAddressTags.leftOut', { count: leftOut })}</p>}
        </OsmEditConfirmation>
    );
};

export default OsmMissingAddressTags;
