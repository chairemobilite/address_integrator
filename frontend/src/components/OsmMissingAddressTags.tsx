import React from 'react';
import type { FeatureCollection } from 'geojson';
import { useTranslation } from 'react-i18next';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';

import { request } from '../socket.js';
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

/** Link to an element or changeset on the OSM website */
const OsmLink = ({ path }: { path: string }): React.JSX.Element => (
    <a href={`https://www.openstreetmap.org/${path}`} target="_blank" rel="noreferrer">
        {path}
    </a>
);

/** Tags to add, e.g. `addr:postcode=G4T 1A1, addr:city=Fatima` */
const describeTags = ({ postcode, city, suburb }: MissingAddressTags): string =>
    [
        postcode && `addr:postcode=${postcode}`,
        city && `addr:city=${city}`,
        suburb && `addr:suburb=${suburb}`,
    ]
        .filter(Boolean)
        .join(', ');

/**
 * Button adding in OSM the missing `addr:postcode`, `addr:city` and `addr:suburb` of the OSM addresses of the map
 * view and of the other OSM elements with the same addresses (see `elementsToComplete`): the elements are listed
 * first, all checked, each with a checkbox and one for all of them, then the checked ones are sent in one changeset. Those the api-server left out are then listed with the
 * reason. Until the user authorized the OSM edits, a link to the OSM page authorizing them is shown instead of the
 * button sending them.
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
                .map(({ osmId, postcode, city, suburb }) => ({ osmId, postcode, city, suburb }))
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
    const toggle = (osmId: string, isChecked: boolean) => {
        const checked = new Set(checkedIds);
        if (isChecked) {
            checked.add(osmId);
        } else {
            checked.delete(osmId);
        }
        setCheckedIds(checked);
    };
    return (
        <section>
            {elements.length === 0 ? (
                <p>{t('osmMissingAddressTags.none')}</p>
            ) : (
                <label style={{ display: 'block' }}>
                    <input
                        type="checkbox"
                        checked={checkedIds.size === elements.length}
                        ref={(input) => {
                            if (input) {
                                input.indeterminate =
                                    checkedIds.size > 0 && checkedIds.size < elements.length;
                            }
                        }}
                        onChange={(e) =>
                            setCheckedIds(
                                new Set(e.target.checked ? elements.map(({ osmId }) => osmId) : [])
                            )
                        }
                    />{' '}
                    <strong>
                        {t('osmMissingAddressTags.checkAll', {
                            checked: checkedIds.size,
                            total: elements.length,
                        })}
                    </strong>
                </label>
            )}
            <div style={{ maxHeight: '20em', overflowY: 'auto' }}>
                {elements.map((element) => (
                    <div key={element.osmId}>
                        <label>
                            <input
                                type="checkbox"
                                checked={checkedIds.has(element.osmId)}
                                onChange={(e) => toggle(element.osmId, e.target.checked)}
                            />{' '}
                            {element.labels.join(', ')}: {describeTags(element)}
                            {element.otherStreet !== null &&
                                ` ${t('osmMissingAddressTags.otherStreet', { street: element.otherStreet })}`}
                        </label>{' '}
                        <OsmLink path={element.osmId} />
                    </div>
                ))}
            </div>
            {leftOut > 0 && <p>{t('osmMissingAddressTags.leftOut', { count: leftOut })}</p>}
            {authorizationUrl !== null && (
                <p>
                    <a href={authorizationUrl} target="_blank" rel="noreferrer">
                        {t('osmMissingAddressTags.authorize')}
                    </a>{' '}
                    {t('osmMissingAddressTags.authorizeThenList')}
                </p>
            )}
            <p>
                {authorizationUrl === null && elements.length > 0 && (
                    <WaButton
                        size="s"
                        variant="brand"
                        disabled={isWorking || checkedIds.size === 0}
                        onClick={() => save(elements)}
                    >
                        {t('osmMissingAddressTags.save', { count: checkedIds.size })}
                    </WaButton>
                )}{' '}
                <WaButton
                    size="s"
                    appearance="outlined"
                    disabled={isWorking}
                    onClick={() => setListed(undefined)}
                >
                    {t('osmMissingAddressTags.cancel')}
                </WaButton>
            </p>
        </section>
    );
};

export default OsmMissingAddressTags;
