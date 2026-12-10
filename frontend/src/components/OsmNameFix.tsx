import React from 'react';
import { useTranslation } from 'react-i18next';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';

import { request } from '../socket.js';

/** Correction of the name tags of an OSM street (`NameFix` in rust/backend/src/db/openstreetmap/name_fixes.rs) */
type NameFix = {
    /** Id of the street in the OSM streets table */
    id: number;
    /** Id of its way in OSM */
    way_id: number;
    name: string | null;
    official_name: string | null;
    /** `name` to save, null when it does not change */
    fixed_name: string | null;
    /** `official_name` to save, null when it does not change */
    fixed_official_name: string | null;
    /** Whether the corrected name only differs by its spelling or by a discriminator added */
    is_spelling_only: boolean;
};

/** Corrections of a street, with the OSM page authorizing the edits until the user accepts it */
type NameFixes = { fixes: NameFix[]; authorization_url: string | null };

type Props = {
    /** Id of the OSM street differing from the RQRR by its name */
    id: number;
    /** Called once the corrections are saved in OSM, to compare the streets again */
    onFixed: () => void;
    onError: (message: string) => void;
};

/** Tags changed by the correction, e.g. `name « Rue a » → « Rue A »` */
const describeFix = (fix: NameFix): string =>
    (
        [
            ['name', fix.name, fix.fixed_name],
            ['official_name', fix.official_name, fix.fixed_official_name],
        ] as const
    )
        .filter(([, , fixed]) => fixed !== null)
        .map(([tag, current, fixed]) => `${tag} « ${current ?? ''} » → « ${fixed} »`)
        .join(', ');

/**
 * Button correcting in OSM the name of the selected OSM street, and of the other OSM ways of the same name
 * differing from the RQRR by the same RQRR name: the corrections are listed first, each with a checkbox, then
 * the checked ones are saved in OSM in one changeset. The ones that only correct the spelling (accents, capital
 * letters, hyphens) or add the discriminator are checked; another name, e.g. a usual name instead of a route
 * number, is to check by the user. Until the user authorized the OSM edits, a link to the OSM page authorizing
 * them is shown instead of the button saving them.
 * @param props.id Id of the OSM street
 * @param props.onFixed Called once the corrections are saved
 * @param props.onError Called with the server error message
 */
const OsmNameFix = ({ id, onFixed, onError }: Props): React.JSX.Element => {
    const { t } = useTranslation();
    // Corrections listed, undefined until asked for
    const [listed, setListed] = React.useState<NameFixes>();
    const [checkedIds, setCheckedIds] = React.useState<number[]>([]);
    const [isWorking, setIsWorking] = React.useState(false);
    // Id of the changeset of the corrections saved
    const [changesetId, setChangesetId] = React.useState<number>();

    React.useEffect(() => {
        setListed(undefined);
        setChangesetId(undefined);
    }, [id]);

    const list = () => {
        setIsWorking(true);
        setChangesetId(undefined);
        request<NameFixes>('osm.nameFixes', id)
            .then((found) => {
                setListed(found);
                setCheckedIds(
                    found.fixes.filter((fix) => fix.is_spelling_only).map((fix) => fix.id)
                );
            })
            .catch((e: Error) => onError(e.message))
            .finally(() => setIsWorking(false));
    };

    const save = () => {
        setIsWorking(true);
        request<number>('osm.saveNameFixes', { id, streetIds: checkedIds })
            .then((saved) => {
                setListed(undefined);
                setChangesetId(saved);
                onFixed();
            })
            .catch((e: Error) => onError(e.message))
            .finally(() => setIsWorking(false));
    };

    if (listed === undefined) {
        return (
            <p>
                <WaButton size="s" appearance="outlined" disabled={isWorking} onClick={list}>
                    {t('osmNameFix.list')}
                </WaButton>
                {changesetId !== undefined && ` ${t('osmNameFix.saved', { changesetId })}`}
            </p>
        );
    }
    return (
        <section>
            {listed.fixes.length === 0 && <p>{t('osmNameFix.none')}</p>}
            {listed.fixes.map((fix) => (
                <label key={fix.id} style={{ display: 'block' }}>
                    <input
                        type="checkbox"
                        checked={checkedIds.includes(fix.id)}
                        onChange={(e) =>
                            setCheckedIds((current) =>
                                e.target.checked
                                    ? [...current, fix.id]
                                    : current.filter((other) => other !== fix.id)
                            )
                        }
                    />{' '}
                    way/{fix.way_id}: {describeFix(fix)}
                    {!fix.is_spelling_only && (
                        <small className="error"> {t('osmNameFix.anotherName')}</small>
                    )}
                </label>
            ))}
            {listed.authorization_url !== null && (
                <p>
                    <a href={listed.authorization_url} target="_blank" rel="noreferrer">
                        {t('osmNameFix.authorize')}
                    </a>{' '}
                    {t('osmNameFix.authorizeThenList')}
                </p>
            )}
            <p>
                {listed.authorization_url === null && listed.fixes.length > 0 && (
                    <WaButton
                        size="s"
                        variant="brand"
                        disabled={isWorking || checkedIds.length === 0}
                        onClick={save}
                    >
                        {t('osmNameFix.save', { count: checkedIds.length })}
                    </WaButton>
                )}{' '}
                <WaButton
                    size="s"
                    appearance="outlined"
                    disabled={isWorking}
                    onClick={() => setListed(undefined)}
                >
                    {t('osmNameFix.cancel')}
                </WaButton>
            </p>
        </section>
    );
};

export default OsmNameFix;
