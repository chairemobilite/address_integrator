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
    /** `official_name:left` and `official_name:right` */
    official_name_left: string | null;
    official_name_right: string | null;
    /** `name` to save, null when it does not change */
    fixed_name: string | null;
    /** `official_name` to save, null when it does not change: both names as a `;` list for a name per side */
    fixed_official_name: string | null;
    /** `official_name:left` and `official_name:right` to save, null when they do not change */
    fixed_official_name_left: string | null;
    fixed_official_name_right: string | null;
    /** Whether the way goes beyond the road segments with the names of its sides: to split in OSM, not saved */
    is_to_split: boolean;
    /** Whether the corrected name only differs by its spelling or by a discriminator added */
    is_spelling_only: boolean;
};

/**
 * Correction of the `name` of a path along the corrected streets: a sidewalk, crossing, path or cycleway with
 * their name (`PathNameFix` in rust/backend/src/db/openstreetmap/name_fixes.rs)
 */
type PathNameFix = {
    /** Id of its way in OSM */
    way_id: number;
    /** Its `highway` value */
    highway: string;
    name: string;
    fixed_name: string;
};

/** Corrections of a street, with the OSM page authorizing the edits until the user accepts it */
type NameFixes = {
    fixes: NameFix[];
    path_fixes: PathNameFix[];
    authorization_url: string | null;
};

type Props = {
    /** Id of the OSM street differing from the RQRR by its name */
    id: number;
    /** Called once the corrections are saved in OSM, to compare the streets again */
    onFixed: () => void;
    onError: (message: string) => void;
};

/** Tags changed by the correction, each with its value and the value to save */
const getFixedTags = (fix: NameFix): [tag: string, current: string | null, fixed: string][] =>
    (
        [
            ['name', fix.name, fix.fixed_name],
            ['official_name', fix.official_name, fix.fixed_official_name],
            ['official_name:left', fix.official_name_left, fix.fixed_official_name_left],
            ['official_name:right', fix.official_name_right, fix.fixed_official_name_right],
        ] as const
    ).flatMap(([tag, current, fixed]) => (fixed === null ? [] : [[tag, current, fixed]]));

/** Tags changed by the correction, e.g. `name « Rue a » → « Rue A »` */
const describeFix = (fix: NameFix): string =>
    getFixedTags(fix)
        .map(([tag, current, fixed]) => `${tag} « ${current ?? ''} » → « ${fixed} »`)
        .join(', ');

/**
 * Button correcting in OSM the name of the selected OSM street, of the other OSM ways of the same name
 * differing from the RQRR by the same RQRR name, and of the paths along them with this name (sidewalks,
 * crossings, paths, cycleways): the corrections are listed first, each with a checkbox, then the checked ones
 * are saved in OSM in one changeset. The ones that only correct the spelling (accents, capital letters,
 * hyphens) or add the discriminator are checked, with the paths of these streets; another name, e.g. a usual
 * name instead of a route number, is to check by the user. A way going beyond the road segments with the names
 * of its sides is listed with its tags to copy, without checkbox: it is to split in OSM first. Until the user authorized the OSM edits, a link to the OSM page authorizing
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
    // Ways of the checked corrections of paths
    const [checkedPathWayIds, setCheckedPathWayIds] = React.useState<number[]>([]);
    const [isWorking, setIsWorking] = React.useState(false);
    // Id of the changeset of the corrections saved
    // Changeset of the saved corrections, null when they were all already in OSM
    const [changesetId, setChangesetId] = React.useState<number | null>();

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
                    found.fixes
                        .filter((fix) => fix.is_spelling_only && !fix.is_to_split)
                        .map((fix) => fix.id)
                );
                // The paths have the name of the streets: checked when it is only spelled differently
                setCheckedPathWayIds(
                    found.fixes.every((fix) => fix.is_spelling_only)
                        ? found.path_fixes.map((fix) => fix.way_id)
                        : []
                );
            })
            .catch((e: Error) => onError(e.message))
            .finally(() => setIsWorking(false));
    };

    const save = () => {
        setIsWorking(true);
        request<number | null>('osm.saveNameFixes', {
            id,
            streetIds: checkedIds,
            pathWayIds: checkedPathWayIds,
        })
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
                {changesetId !== undefined &&
                    ` ${changesetId === null ? t('osmNameFix.alreadyFixed') : t('osmNameFix.saved', { changesetId })}`}
            </p>
        );
    }
    const checkedCount = checkedIds.length + checkedPathWayIds.length;
    const fixesToSplit = listed.fixes.filter((fix) => fix.is_to_split);
    const fixesToSave = listed.fixes.filter((fix) => !fix.is_to_split);
    return (
        <section>
            {listed.fixes.length === 0 && <p>{t('osmNameFix.none')}</p>}
            {fixesToSplit.map((fix) => (
                <p key={fix.id}>
                    way/{fix.way_id}: {t('osmNameFix.toSplit')}
                    {getFixedTags(fix).map(([tag, , fixed]) => (
                        <code key={tag} style={{ display: 'block', userSelect: 'all' }}>
                            {tag}={fixed}
                        </code>
                    ))}
                </p>
            ))}
            {fixesToSave.map((fix) => (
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
            {listed.path_fixes.map((fix) => (
                <label key={fix.way_id} style={{ display: 'block' }}>
                    <input
                        type="checkbox"
                        checked={checkedPathWayIds.includes(fix.way_id)}
                        onChange={(e) =>
                            setCheckedPathWayIds((current) =>
                                e.target.checked
                                    ? [...current, fix.way_id]
                                    : current.filter((other) => other !== fix.way_id)
                            )
                        }
                    />{' '}
                    way/{fix.way_id} ({fix.highway}): name « {fix.name} » → « {fix.fixed_name} »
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
                        disabled={isWorking || checkedCount === 0}
                        onClick={save}
                    >
                        {t('osmNameFix.save', { count: checkedCount })}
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
