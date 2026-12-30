import React, { JSX } from 'react';
import { createPortal } from 'react-dom';
import { useTranslation } from 'react-i18next';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';

import { request, socket } from '../socket.js';
import type { FeatureCollection } from 'geojson';

import SplitStreet from './SplitStreet.js';
import StreetCandidates, { type CandidateLink, type StreetCandidate } from './StreetCandidates.js';
import StreetLanguageSelect from './StreetLanguageSelect.js';
import StreetTextDialog from './StreetTextDialog.js';
import StreetList, {
    type KeyAddressCounts,
    type ListedStreet,
    type StreetAction,
} from './StreetList.js';
import { downloadGeojson } from './downloadGeojson.js';
import QoReportDialog, { type QoMissingDiscriminator } from './QoReportDialog.js';
import type { ReplacedOsm } from './OsmDownloadControl.js';
import ResetCombinedStreets from './ResetCombinedStreets.js';
import { findDifference, findRqrrStreet, locateStreet } from './streetMapLocation.js';
import {
    missingSourcesNote,
    missingSourcesReason,
    streetWithoutDiscriminator,
    toCheckReason,
} from './toCheckReason.js';
import type { StreetNameLocation } from './StreetSearch.js';
import {
    hasIncompleteStreet,
    listedCombined,
    listedSummary,
    type CombinedStreet,
    type ErroredStreet,
    type LinkedStreet,
    type StartSummary,
    type StreetDifference,
    type StreetLocation,
    type StreetSummary,
} from './combinedStreetModels.js';

/** Changes of a municipality after which its streets were combined again (see `followedChanges`) */
export type FollowedChanges = Pick<CombinedStreetsProps, 'osmDownloaded' | 'differingKeys'> & {
    /** Whether the differing streets were compared at least once, or the OSM streets downloaded: the first
     * comparison is followed by a combination, for the streets decided before the page was loaded */
    compared?: boolean;
    /** Whether the last combination failed, e.g. the api-server was stopped: the changes it followed are still
     * to combine, with the next ones */
    failed?: boolean;
};

type CombinedStreetsProps = {
    municipalityCode: number;
    municipalityName: string;
    /** Called with the RQRR street of the clicked combined street, shown on the map */
    onSelect: (street: StreetNameLocation) => void;
    /** Called with the first piece differing between RQRR and OSM and the extent of all of them */
    onSelectDifference: (difference: StreetDifference) => void;
    /** Called with the OSM streets (first one selected) and property registry address points of a street
     * without RQRR segment, and the extent of all of them */
    onLocate: (location: StreetLocation) => void;
    /** Called with the sections of the street being split, to show on the map */
    onSectionsChange: (sections: FeatureCollection | undefined) => void;
    /** Incremented after a street is reported or its difference ignored, to load the reports again */
    ignoredVersion: number;
    /** Last OSM download, after which the streets of the municipality that can now be combined are saved */
    osmDownloaded: ReplacedOsm[] | undefined;
    /** Keys of the street names of the municipality differing between RQRR and OSM, sorted, each time they are
     * compared: after a difference is ignored or reported, or no longer, the streets are combined again only
     * when these keys changed, a street being combined once it has no difference left. Undefined while they
     * load. */
    differingKeys: string[] | undefined;
    /** OSM download and differing keys already followed by a combination, by municipality code. Kept by the
     * parent and updated here: this panel is removed in the addresses mode, and what was followed is not
     * combined again when it comes back. */
    followedChanges: Map<number, FollowedChanges>;
    /** Called after the validation or an action on a street, which change the combined streets, and after each
     * combination following a download or a decision, even without result: the map then computes its streets */
    onCombinedChange: () => void;
    /** Incremented when the street is deselected on the map, which empties the details of the left panel */
    deselectVersion: number;
    /** Key of the street selected on the map when it is in this municipality and not combined, or combined with
     * an error: its details and actions are shown in the left panel, as when clicked in a list */
    selectedKey: string | undefined;
    /** Element of the left panel where the reason and the reports of the clicked street to check go */
    detailsElement: HTMLElement | null;
    onError: (message: string) => void;
};

/**
 * Street validation of a municipality: a button that saves the streets with the same normalized name in
 * RQRR, the property registry and OSM, and the lists of the confirmed combined streets, of the streets
 * differing between RQRR and OSM, of the streets in too few sources and of the ignored streets. The
 * last validation gives the streets differing between RQRR and OSM (before, the unconfirmed combined
 * streets) and the streets in too few sources.
 * @param props.municipalityCode Code of the municipality
 * @param props.municipalityName Name of the municipality
 * @param props.onSelect Called with the RQRR street of the clicked combined street
 * @param props.onSelectDifference Called with the differing pieces of a street of the differences list
 * @param props.onLocate Called with the OSM streets and property registry points of a street without RQRR
 * @param props.onSectionsChange Called with the sections of the street being split
 * @param props.ignoredVersion Incremented after a report or an ignored difference
 * @param props.osmDownloaded Last OSM download
 * @param props.differingKeys Keys of the street names of the municipality differing between RQRR and OSM
 * @param props.followedChanges Changes already followed by a combination, by municipality code
 * @param props.onCombinedChange Called after the validation, an action on a street or a combination
 * @param props.deselectVersion Incremented when the street is deselected on the map
 * @param props.selectedKey Key of the street selected on the map when not combined or combined with an error
 * @param props.detailsElement Element of the left panel for the details of the clicked street to check
 * @param props.onError Called with the server error message
 */
const CombinedStreets = ({
    municipalityCode,
    municipalityName,
    onSelect,
    onSelectDifference,
    onLocate,
    onSectionsChange,
    ignoredVersion,
    osmDownloaded,
    differingKeys,
    followedChanges,
    onCombinedChange,
    deselectVersion,
    selectedKey,
    detailsElement,
    onError,
}: CombinedStreetsProps): JSX.Element => {
    const { t } = useTranslation();
    const [streets, setStreets] = React.useState<CombinedStreet[]>([]);
    // Municipality whose combined streets are loaded
    const [listedCode, setListedCode] = React.useState<number>();
    // Progress message while the validation runs, undefined otherwise
    const [progress, setProgress] = React.useState<string>();
    // Whether the streets are combined again after an OSM download or a decision (see `combineAgain`), which
    // can end while the validation runs
    const [isCombining, setIsCombining] = React.useState(false);
    const [summary, setSummary] = React.useState<StartSummary>();
    // Street of the "À vérifier" list being split into sections
    const [splitting, setSplitting] = React.useState<ListedStreet>();
    // Whether the streets in several parts are split one after the other
    const [browsing, setBrowsing] = React.useState(false);
    // Keys of the streets passed while browsing: postponed, they stay in the summary until the session ends
    const [passedKeys, setPassedKeys] = React.useState<string[]>([]);
    // Odonymie Québec odonyms reported to the Commission de toponymie, and the one being reported
    const [qoReports, setQoReports] = React.useState<string[]>([]);
    const [reportingQo, setReportingQo] = React.useState<QoMissingDiscriminator>();
    // Street whose name is being corrected by hand
    const [editing, setEditing] = React.useState<ListedStreet>();
    // Street being marked as errored, with a reason
    const [erroring, setErroring] = React.useState<ListedStreet>();
    // Street of the "À vérifier" or "Absentes d’une source requise" list clicked, with its reason in the left
    // panel
    const [checkingKey, setCheckingKey] = React.useState<string>();
    React.useEffect(() => setCheckingKey(undefined), [deselectVersion]);
    React.useEffect(() => {
        if (selectedKey !== undefined) {
            setCheckingKey(selectedKey);
        }
    }, [selectedKey]);

    // Streets replaced, added as alternate name or corrected by the user, whose action can be undone
    const [linkedStreets, setLinkedStreets] = React.useState<LinkedStreet[]>([]);
    // Streets marked as errored by the user, which can be undone
    const [erroredStreets, setErroredStreets] = React.useState<ErroredStreet[]>([]);

    const load = React.useCallback(
        () =>
            Promise.all([
                request<CombinedStreet[]>('combinedStreets.list', municipalityCode).then(
                    (listed) => {
                        setStreets(listed);
                        setListedCode(municipalityCode);
                    }
                ),
                request<LinkedStreet[]>('combinedStreets.linked', municipalityCode).then(
                    setLinkedStreets
                ),
                request<ErroredStreet[]>('combinedStreets.errored', municipalityCode).then(
                    setErroredStreets
                ),
            ]).catch((e: Error) => onError(e.message)),
        [municipalityCode]
    );
    // Again after a report or an ignored difference, which are manual actions on the street
    React.useEffect(() => {
        load();
    }, [load, ignoredVersion]);
    const loadQoReports = React.useCallback(
        () =>
            request<{ odonym: string }[]>('quebecOdonyms.reports', municipalityCode)
                .then((reports) => setQoReports(reports.map((report) => report.odonym)))
                .catch((e: Error) => onError(e.message)),
        [municipalityCode]
    );
    React.useEffect(() => {
        loadQoReports();
    }, [loadQoReports]);
    // RQRR names whose segments are all reported to the ministry, checked in the lists
    const [reportedRqrrNames, setReportedRqrrNames] = React.useState<string[]>([]);
    React.useEffect(() => {
        request<string[]>('rqrr.reportedNames', municipalityCode)
            .then(setReportedRqrrNames)
            .catch((e: Error) => onError(e.message));
    }, [municipalityCode, ignoredVersion]);
    // RQRR names whose segments are all postponed, e.g. a proposed street: not combined, listed apart
    const [postponedRqrrNames, setPostponedRqrrNames] = React.useState<string[]>([]);
    React.useEffect(() => {
        request<string[]>('rqrr.postponedNames', municipalityCode)
            .then(setPostponedRqrrNames)
            .catch((e: Error) => onError(e.message));
    }, [municipalityCode, ignoredVersion]);
    // Keys of the streets with a report to send to the ministry: a reported RQRR segment, or an OSM street
    // missing from the RQRR
    const [reportedKeys, setReportedKeys] = React.useState<string[]>([]);
    React.useEffect(() => {
        request<string[]>('rqrr.reportedStreetKeys', municipalityCode)
            .then(setReportedKeys)
            .catch((e: Error) => onError(e.message));
    }, [municipalityCode, ignoredVersion]);
    // Keys of the OSM streets reported as missing from the RQRR, the others of the same name being
    // ignored
    const [reportedMissingOsmKeys, setReportedMissingOsmKeys] = React.useState<string[]>([]);
    React.useEffect(() => {
        request<string[]>('rqrr.reportedMissingOsmKeys', municipalityCode)
            .then(setReportedMissingOsmKeys)
            .catch((e: Error) => onError(e.message));
    }, [municipalityCode, ignoredVersion]);
    // Address counts of the clicked streets by key, loaded on click (too slow for a whole city): e.g. a
    // street in DGEQ only without address is an old name
    const [addressCounts, setAddressCounts] = React.useState<Record<string, KeyAddressCounts>>({});
    React.useEffect(() => setAddressCounts({}), [municipalityCode]);
    const loadAddressCounts = (street: ListedStreet) =>
        request<KeyAddressCounts>('combinedStreets.addressCountsByKey', {
            municipalityCode,
            name: street.name,
            sources: street.sources,
        })
            .then((counts) => setAddressCounts((current) => ({ ...current, [street.key]: counts })))
            .catch((e: Error) => onError(e.message));
    // Address counts of all the streets of a list not counted yet, a few requests at a time
    const loadAllAddressCounts = async (streets: ListedStreet[]) => {
        const toCount = streets.filter((street) => !addressCounts[street.key]);
        for (let i = 0; i < toCount.length; i += 4) {
            await Promise.all(toCount.slice(i, i + 4).map(loadAddressCounts));
        }
    };
    // A street only in Odonymie Québec is ignored without saving anything: once in RQRR or RQA, the
    // validation combines it with them
    const isQoOnly = (street: StreetSummary) => street.sources.join() === 'QO';
    // Street reported to the ministry: its RQRR segments, or without RQRR segment, its OSM streets missing from
    // the RQRR. It is listed with the reported streets, where a RQRR one not combined yet is confirmed
    const isReported = (street: StreetSummary) =>
        street.rqrr_name
            ? reportedRqrrNames.includes(street.rqrr_name)
            : reportedMissingOsmKeys.includes(street.normalized);
    // Street whose RQRR segments are all postponed: to check again later, without combining it
    const isPostponed = (street: StreetSummary) =>
        !!street.rqrr_name && postponedRqrrNames.includes(street.rqrr_name);
    // Summary of the last validation, to show the lists without running the validation again
    React.useEffect(() => {
        setSummary(undefined);
        request<StartSummary | null>('streetValidation.summary', municipalityCode)
            .then((saved) => setSummary(saved ?? undefined))
            .catch((e: Error) => onError(e.message));
    }, [municipalityCode]);

    // Step of the validation sent by the api-server (see `start` in api/street_validation.rs)
    const showProgress = (step: string) => setProgress(t(`combinedStreets.progress.${step}`));
    const validate = () => {
        setProgress(t('combinedStreets.progress.starting'));
        socket.on('streetValidation.progress', showProgress);
        request<StartSummary>('streetValidation.start', municipalityCode)
            .then((result) => {
                setSummary(result);
                onCombinedChange();
                return load();
            })
            .catch((e: Error) => onError(e.message))
            .finally(() => {
                socket.off('streetValidation.progress', showProgress);
                setProgress(undefined);
            });
    };

    // A street waits for its RQRR / OSM differences to be corrected in OSM, ignored or reported before being
    // combined: after an OSM streets download, or once a decision leaves a street without difference, the
    // streets of the municipality that can be combined are saved without a new validation. This takes time in a large municipality: what happens
    // meanwhile is followed by a single other run, started when this one ends.
    const combining = React.useRef({ running: false, again: false });
    const combineAgain = React.useCallback(() => {
        if (combining.current.running) {
            combining.current.again = true;
            return;
        }
        combining.current = { running: true, again: false };
        setIsCombining(true);
        request<StartSummary | null>('streetValidation.refresh', municipalityCode)
            .then((result) => {
                // The map waits for the combination to compute its streets again, whatever its result
                onCombinedChange();
                // `null` when the street names of the municipality were never validated
                if (!result) {
                    return;
                }
                setSummary(result);
                return load();
            })
            .catch((e: Error) => {
                followedChanges.set(municipalityCode, {
                    osmDownloaded: undefined,
                    differingKeys: undefined,
                    ...followedChanges.get(municipalityCode),
                    failed: true,
                });
                onCombinedChange();
                onError(e.message);
            })
            .finally(() => {
                setIsCombining(false);
                const { again } = combining.current;
                combining.current = { running: false, again: false };
                if (again) {
                    combineAgain();
                }
            });
    }, [municipalityCode, load]);
    React.useEffect(() => {
        const followed = followedChanges.get(municipalityCode);
        const streetsDownloaded =
            osmDownloaded !== followed?.osmDownloaded &&
            osmDownloaded?.some(
                (replaced) =>
                    replaced.municipalityCode === municipalityCode && replaced.streets !== undefined
            );
        // A street decided before the page was loaded, e.g. when the combination following its decision failed, is
        // combined at the first comparison
        const isFirstComparison =
            !streetsDownloaded && differingKeys !== undefined && !followed?.compared;
        // The streets first compared after a download are only recorded: the combination following the
        // download has them
        const hasDecidedStreet =
            !streetsDownloaded &&
            differingKeys !== undefined &&
            followed?.differingKeys !== undefined &&
            differingKeys.join('\n') !== followed.differingKeys.join('\n');
        followedChanges.set(municipalityCode, {
            osmDownloaded,
            differingKeys: streetsDownloaded
                ? undefined
                : (differingKeys ?? followed?.differingKeys),
            compared: followed?.compared || streetsDownloaded || differingKeys !== undefined,
        });
        if (streetsDownloaded || hasDecidedStreet || isFirstComparison || followed?.failed) {
            combineAgain();
        }
    }, [osmDownloaded, differingKeys, municipalityCode]);

    // Download the RQRR road segments reported to the ministry, to send them
    const exportReports = () =>
        downloadGeojson(
            'rqrr.reportsGeojson',
            municipalityCode,
            `rqrr-signalements-${municipalityCode}.geojson`
        ).catch((e: Error) => onError(e.message));
    // Download the Odonymie Québec odonyms reported to the Commission de toponymie, to send them
    const exportQoReports = () =>
        downloadGeojson(
            'quebecOdonyms.reportsGeojson',
            municipalityCode,
            `oq-signalements-${municipalityCode}.geojson`
        ).catch((e: Error) => onError(e.message));

    // Odonymie Québec odonym of the street to check missing its RQRR discriminator, with the RQRR names
    // to check with this discriminator, undefined when the name without discriminator is not in it
    const qoMissingDiscriminator = (street: ListedStreet): QoMissingDiscriminator | undefined => {
        const toCheck = summary?.to_check.find((other) => other.normalized === street.key);
        const qo = toCheck && streetWithoutDiscriminator(toCheck, summary?.queue ?? []);
        if (!qo?.sources.includes('QO')) {
            return undefined;
        }
        const rqrrNames = (summary?.to_check ?? [])
            .filter((other) => streetWithoutDiscriminator(other, [qo]))
            .flatMap((other) => (other.rqrr_name ? [other.rqrr_name] : []));
        return { odonym: qo.name, rqrrNames };
    };
    const isQoReported = (street: ListedStreet) => {
        const odonym = qoMissingDiscriminator(street)?.odonym;
        return odonym !== undefined && qoReports.includes(odonym);
    };
    const cancelQoReport = (street: ListedStreet) =>
        request<null>('quebecOdonyms.setReport', {
            municipalityCode,
            odonym: qoMissingDiscriminator(street)?.odonym,
            report: null,
        })
            .then(loadQoReports)
            .catch((e: Error) => onError(e.message));

    // Reason of the street to check, its actions (those of its list of the streets panel) and its Odonymie
    // Québec report, shown in the left panel
    const toCheckDetails = (street: StreetSummary, reason: string, actions: StreetAction[]) => {
        const listed = listedSummary(street);
        const reported = isQoReported(listed);
        return (
            <section className="to-check-details">
                <h3>{street.name}</h3>
                <p>{reason}</p>
                {actions.map((action) => (
                    <WaButton
                        key={action.label}
                        size="s"
                        variant="brand"
                        onClick={() => action.onClick(listed)}
                    >
                        {action.label}
                    </WaButton>
                ))}
                {reported && <p>{t('combinedStreets.qoReported')}</p>}
                {qoMissingDiscriminator(listed) && (
                    <WaButton
                        size="s"
                        appearance="outlined"
                        onClick={() =>
                            reported
                                ? cancelQoReport(listed)
                                : setReportingQo(qoMissingDiscriminator(listed))
                        }
                    >
                        {reported
                            ? t('combinedStreets.cancelQoReport')
                            : t('combinedStreets.reportToQo')}
                    </WaButton>
                )}
            </section>
        );
    };

    // An action returns the updated summary, without the perfect matches saved at start
    const updateSummary = (result: Omit<StartSummary, 'saved_perfect_matches'>) => {
        setSummary((current) => current && { ...current, ...result });
        onCombinedChange();
        return load();
    };

    // The user confirms that the street is legit: it is kept and combined
    const confirm = (street: ListedStreet) =>
        request<Omit<StartSummary, 'saved_perfect_matches'>>('streetValidation.action', {
            municipalityCode,
            normalized: street.key,
            action: 'keep',
        })
            .then(updateSummary)
            .catch((e: Error) => onError(e.message));

    // The street is ignored in the municipality, e.g. an old name or an island without street
    const ignore = (street: ListedStreet) =>
        request<Omit<StartSummary, 'saved_perfect_matches'>>('streetValidation.action', {
            municipalityCode,
            normalized: street.key,
            action: 'ignoreMunicipality',
        })
            .then(updateSummary)
            .catch((e: Error) => onError(e.message));

    // The street is proposed or under construction, e.g. only in OSM: combined, to check again in the future
    const postpone = (street: ListedStreet) =>
        request<Omit<StartSummary, 'saved_perfect_matches'>>('streetValidation.action', {
            municipalityCode,
            normalized: street.key,
            action: 'future',
        })
            .then(updateSummary)
            .catch((e: Error) => onError(e.message));

    // Action with a text entered in a `StreetTextDialog`, which shows the server error
    const saveWithText = (
        street: ListedStreet | undefined,
        action: { action: 'edit'; name: string } | { action: 'error'; reason: string }
    ) =>
        request<Omit<StartSummary, 'saved_perfect_matches'>>('streetValidation.action', {
            municipalityCode,
            normalized: street?.key,
            ...action,
        }).then(updateSummary);

    // The street is combined with the chosen candidate: replaced by it, or added as its alternate name
    const linkToCandidate = (
        street: StreetSummary,
        kind: CandidateLink,
        candidate: StreetCandidate
    ) =>
        request<Omit<StartSummary, 'saved_perfect_matches'>>('streetValidation.action', {
            municipalityCode,
            normalized: street.normalized,
            action: kind,
            target: candidate.normalized,
            similarity: [candidate.core_similarity, candidate.global_similarity],
            viaSearch: false,
        })
            .then(updateSummary)
            .catch((e: Error) => onError(e.message));

    // The replacement, alternate name or correction of the street is undone, the street is to check again
    const unlink = (street: ListedStreet) =>
        request<Omit<StartSummary, 'saved_perfect_matches'>>('streetValidation.action', {
            municipalityCode,
            normalized: street.key,
            action: 'unlink',
        })
            .then(updateSummary)
            .catch((e: Error) => onError(e.message));

    // The confirmation of the street is undone, the street is to confirm or correct again
    const unconfirm = (street: ListedStreet) =>
        request<Omit<StartSummary, 'saved_perfect_matches'>>('streetValidation.action', {
            municipalityCode,
            normalized: street.key,
            action: 'unconfirm',
        })
            .then(updateSummary)
            .catch((e: Error) => onError(e.message));

    // The error of the street is undone, the street is to validate again
    const undoError = (street: ListedStreet) =>
        request<Omit<StartSummary, 'saved_perfect_matches'>>('streetValidation.action', {
            municipalityCode,
            normalized: street.key,
            action: 'undoError',
        })
            .then(updateSummary)
            .catch((e: Error) => onError(e.message));

    // The sections of the split street are deleted, the street is to check (and split) again
    const unsplit = (street: ListedStreet) =>
        request<Omit<StartSummary, 'saved_perfect_matches'>>('streetValidation.action', {
            municipalityCode,
            normalized: street.splitFrom,
            action: 'unsplit',
        })
            .then(updateSummary)
            .catch((e: Error) => onError(e.message));

    const split = (street: ListedStreet) => {
        setSplitting(street);
        if (street.rqrrName) {
            select(street);
        }
    };

    // RQRR streets in several parts among the streets to check, the others missing a discriminator in
    // another source (see `toCheckReason`)
    const inSeveralParts = (result: Pick<StartSummary, 'to_check' | 'queue'>) =>
        result.to_check.filter(
            (street) => street.rqrr_name && !streetWithoutDiscriminator(street, result.queue)
        );
    // After an action on the street being split: the next street in several parts when browsing them
    const afterSplitAction = (
        result: Omit<StartSummary, 'saved_perfect_matches'>,
        passed: string[] = passedKeys
    ) => {
        const next = browsing
            ? inSeveralParts(result).find((street) => !passed.includes(street.normalized))
            : undefined;
        if (next) {
            split(listedSummary(next));
        } else {
            setSplitting(undefined);
            setBrowsing(false);
        }
        return updateSummary(result);
    };
    // Action on the street being split other than the split: kept as one street, or postponed
    const splittingAction = (action: 'keep' | 'postpone') => {
        if (!splitting) {
            return Promise.resolve();
        }
        const passed = action === 'postpone' ? [...passedKeys, splitting.key] : passedKeys;
        setPassedKeys(passed);
        return request<Omit<StartSummary, 'saved_perfect_matches'>>('streetValidation.action', {
            municipalityCode,
            normalized: splitting.key,
            action,
        })
            .then((result) => afterSplitAction(result, passed))
            .catch((e: Error) => onError(e.message));
    };

    // The RQRR names are searched with the street search, which also gives the segments extent. A section
    // of a split street is found by its name (with its discriminator), the others by their RQRR name.
    const select = (street: ListedStreet) =>
        findRqrrStreet(municipalityCode, street)
            .then((found) =>
                found
                    ? onSelect(found)
                    : onError(t('combinedStreets.rqrrNotFound', { name: street.rqrrName }))
            )
            .catch((e: Error) => onError(e.message));

    const selectDifference = (street: ListedStreet) =>
        findDifference(municipalityCode, street)
            .then((difference) => (difference ? onSelectDifference(difference) : select(street)))
            .catch((e: Error) => onError(e.message));

    // The street is combined with the name corrected by hand, whatever its sources
    const editAction: StreetAction = {
        label: t('combinedStreets.actions.edit'),
        onClick: setEditing,
    };
    // The name of the street is to correct in its source
    const errorAction: StreetAction = {
        label: t('combinedStreets.actions.error'),
        onClick: setErroring,
    };
    // Actions of a street to check, in its list and in the left panel
    const toCheckActions: StreetAction[] = [
        {
            label: t('combinedStreets.actions.confirm'),
            onClick: confirm,
            when: (street) => !street.hasInvalidParentheses,
        },
        {
            label: t('splitStreet.split'),
            onClick: (street) => {
                setBrowsing(false);
                split(street);
            },
            when: (street) => !street.hasInvalidParentheses,
        },
        // A name with invalid parentheses is not combined as it is
        {
            label: t('combinedStreets.actions.ignore'),
            onClick: ignore,
            when: (street) => !!street.hasInvalidParentheses,
        },
        {
            label: t('combinedStreets.actions.postpone'),
            onClick: postpone,
            when: (street) => !!street.hasInvalidParentheses,
        },
        editAction,
        errorAction,
    ];
    // A RQRR street missing from a source, e.g. the property registry, is combined once confirmed
    const missingActions: StreetAction[] = [
        {
            label: t('combinedStreets.actions.confirm'),
            onClick: confirm,
            when: (street) => !!street.rqrrName && !street.hasInvalidParentheses,
        },
        {
            label: t('combinedStreets.actions.ignore'),
            onClick: ignore,
            when: (street) => !street.rqrrName || !!street.hasInvalidParentheses,
        },
        {
            label: t('combinedStreets.actions.postpone'),
            onClick: postpone,
            when: (street) => !street.rqrrName || !!street.hasInvalidParentheses,
        },
        editAction,
        errorAction,
    ];
    // Actions of a street missing from a required source in the left panel: a reported one is only confirmed,
    // as in the list of the reported streets
    const queuedActions = (street: StreetSummary) =>
        missingActions.filter(
            (action) =>
                action.when?.(listedSummary(street)) !== false &&
                (action.onClick === confirm || !isReported(street))
        );
    // Street replaced, added as alternate name or corrected, with its target as note
    const listedLinked = (street: LinkedStreet): ListedStreet => ({
        key: street.normalized,
        name: street.name,
        sources: [],
        rqrrName: null,
        note: `${t(`combinedStreets.linkLabels.${street.action}`)} ${street.target}`,
    });
    // Street marked as errored, with its reason as note
    const listedErrored = (street: ErroredStreet): ListedStreet => ({
        key: street.normalized,
        name: street.name,
        sources: [],
        rqrrName: null,
        note: street.reason ?? undefined,
    });
    const byKey = (street: StreetSummary) => street.normalized === checkingKey;
    const toCheck = summary?.to_check.find(byKey);
    const queued = summary?.queue.find(byKey);
    const manual = streets.find((street) => street.normalized === checkingKey);
    const combined = streets.filter((street) => !street.is_ignored);
    const selectQueued = (street: ListedStreet) => {
        setCheckingKey(street.key);
        return street.rqrrName ? select(street) : locate(street);
    };
    const locate = (street: ListedStreet) =>
        locateStreet(municipalityCode, street)
            .then((location) =>
                location
                    ? onLocate(location)
                    : onError(t('combinedStreets.notFound', { name: street.name }))
            )
            .catch((e: Error) => onError(e.message));
    // A street of the lists to correct can be shown when in RQRR, OSM or the property registry
    const isLocatable = (street: ListedStreet) =>
        !!street.rqrrName || street.sources.includes('OSM') || street.sources.includes('PR');
    // Combined streets differing between RQRR and OSM, not confirmed, and the streets not combined for it
    const differences = [
        ...combined
            .filter((street) => !street.confirmed && street.manual_actions.length === 0)
            .map(listedCombined),
        ...(summary?.osm_mismatched ?? []).map(listedSummary),
    ];
    // Undo of the split of a street, on each of its sections: these have a manual action (the split), so
    // they are in the list of the combined streets, and in the differences only once this action is removed
    const undoSplitActions = summary && [
        {
            label: t('combinedStreets.actions.undo'),
            onClick: unsplit,
            when: (street: ListedStreet) => !!street.splitFrom,
        },
    ];
    // Undo actions of a combined street, in its list and in the left panel
    const combinedActions = summary && [
        ...(undoSplitActions ?? []),
        {
            label: t('combinedStreets.actions.unconfirm'),
            onClick: unconfirm,
            when: (street: ListedStreet) =>
                streets.some(
                    (combined) =>
                        combined.normalized === street.key && combined.is_confirmed_by_user
                ),
        },
    ];
    // Streets missing from a required source, to confirm
    const missingFromSources = (summary?.queue ?? [])
        .filter((street) => !isReported(street) && !isPostponed(street) && !isQoOnly(street))
        .map((street) => ({
            ...listedSummary(street),
            note: street.has_invalid_parentheses
                ? t('toCheckReason.invalidParenthesesNote')
                : missingSourcesNote(street),
        }));
    // Once the streets are validated, none is left in the lists to confirm or correct, and none is incomplete:
    // a street with an action of the user is in none of these lists
    const hasNothingLeft =
        !!summary &&
        listedCode === municipalityCode &&
        summary.to_check.length === 0 &&
        differences.length === 0 &&
        missingFromSources.length === 0 &&
        // A reported RQRR street is combined only once confirmed in the list of the reported streets
        !summary.queue.some((street) => !!street.rqrr_name && isReported(street)) &&
        !hasIncompleteStreet(streets);
    // The municipality is complete only once the whole validation confirmed it: the streets combined again
    // after an OSM download or a decision skip steps of the validation, and an action changes the streets
    const isComplete = hasNothingLeft && summary.fully_validated === true;
    // The whole validation is started once nothing is left, once per summary: not again after it failed
    const confirmedSummary = React.useRef<StartSummary | undefined>(undefined);
    React.useEffect(() => {
        if (
            !hasNothingLeft ||
            isComplete ||
            progress !== undefined ||
            isCombining ||
            confirmedSummary.current === summary
        ) {
            return;
        }
        confirmedSummary.current = summary;
        validate();
    }, [hasNothingLeft, isComplete, progress, isCombining, summary]);
    return (
        <section className="combined-streets">
            <h2>
                {t('combinedStreets.title', { municipality: municipalityName })}
                {isComplete && (
                    <span
                        className="combined-street-confirmed"
                        title={t('combinedStreets.complete')}
                    >
                        {' ✓'}
                    </span>
                )}
            </h2>
            <WaButton size="s" loading={progress !== undefined} onClick={validate}>
                {summary ? t('combinedStreets.revalidate') : t('combinedStreets.validate')}
            </WaButton>
            {!summary && (
                <p>
                    <small>{t('combinedStreets.validateHint')}</small>
                </p>
            )}
            <WaButton size="s" appearance="outlined" onClick={exportReports}>
                {t('combinedStreets.exportRqrrReports')}
            </WaButton>
            <WaButton size="s" appearance="outlined" onClick={exportQoReports}>
                {t('combinedStreets.exportQoReports')}
            </WaButton>
            <QoReportDialog
                municipalityCode={municipalityCode}
                reporting={reportingQo}
                onSaved={() => {
                    setReportingQo(undefined);
                    loadQoReports();
                }}
                onClose={() => setReportingQo(undefined)}
                onError={onError}
            />
            <StreetTextDialog
                street={editing}
                title={t('combinedStreets.edit.title')}
                description={t('combinedStreets.edit.description')}
                label={t('combinedStreets.edit.name')}
                initialText={editing?.name}
                onSave={(name) =>
                    saveWithText(editing, { action: 'edit', name }).then(() =>
                        setEditing(undefined)
                    )
                }
                onClose={() => setEditing(undefined)}
            />
            <StreetTextDialog
                street={erroring}
                title={t('combinedStreets.error.title')}
                description={t('combinedStreets.error.description')}
                label={t('combinedStreets.error.reason')}
                onSave={(reason) =>
                    saveWithText(erroring, { action: 'error', reason }).then(() =>
                        setErroring(undefined)
                    )
                }
                onClose={() => setErroring(undefined)}
            />
            <ResetCombinedStreets
                municipalityCode={municipalityCode}
                municipalityName={municipalityName}
                disabled={progress !== undefined || isCombining}
                onReset={() => {
                    setSummary(undefined);
                    setSplitting(undefined);
                    setBrowsing(false);
                    onCombinedChange();
                    return load();
                }}
                onError={onError}
            />
            {(progress || isCombining) && (
                <p>{progress ?? t('combinedStreets.progress.combining')}</p>
            )}
            {summary && (
                <p>{t('combinedStreets.added', { count: summary.saved_perfect_matches })}</p>
            )}
            <h3 className="street-group">{t('combinedStreets.groups.confirmed')}</h3>
            <StreetList
                addressCounts={addressCounts}
                onShow={(street) => {
                    loadAddressCounts(street);
                    setCheckingKey(street.key);
                }}
                onCountAll={loadAllAddressCounts}
                title={t('combinedStreets.lists.combined')}
                streets={combined
                    .filter((street) => street.confirmed || street.manual_actions.length > 0)
                    .map(listedCombined)}
                onSelect={select}
                onManualClick={(street) => setCheckingKey(street.key)}
                actions={combinedActions}
            />
            <h3 className="street-group">{t('combinedStreets.groups.toCorrect')}</h3>
            {summary && (
                <StreetList
                    addressCounts={addressCounts}
                    onShow={loadAddressCounts}
                    onCountAll={loadAllAddressCounts}
                    title={t('combinedStreets.lists.toCheck')}
                    streets={summary.to_check.map((street) => ({
                        ...listedSummary(street),
                        note: street.has_invalid_parentheses
                            ? t('toCheckReason.invalidParenthesesNote')
                            : undefined,
                    }))}
                    onSelect={(street) => {
                        setCheckingKey(street.key);
                        select(street);
                    }}
                    actions={toCheckActions}
                />
            )}
            {summary && inSeveralParts(summary).length > 0 && (
                <WaButton
                    size="s"
                    appearance="outlined"
                    onClick={() => {
                        setBrowsing(true);
                        setPassedKeys([]);
                        split(listedSummary(inSeveralParts(summary)[0]));
                    }}
                >
                    {t('combinedStreets.browseSeveralParts', {
                        count: inSeveralParts(summary).length,
                    })}
                </WaButton>
            )}
            {summary &&
                toCheck &&
                detailsElement &&
                createPortal(
                    toCheckDetails(
                        toCheck,
                        toCheck.has_invalid_parentheses
                            ? t('toCheckReason.invalidParentheses')
                            : toCheckReason(
                                  toCheck,
                                  summary.queue,
                                  summary.osm_without_discriminator?.includes(toCheck.normalized) ??
                                      false
                              ),
                        toCheckActions.filter(
                            (action) => action.when?.(listedSummary(toCheck)) !== false
                        )
                    ),
                    detailsElement
                )}
            {queued &&
                detailsElement &&
                createPortal(
                    <>
                        {toCheckDetails(
                            queued,
                            isReported(queued)
                                ? t('combinedStreets.reportedNothingElse')
                                : isPostponed(queued)
                                  ? t('combinedStreets.postponedNothingElse')
                                  : queued.has_invalid_parentheses
                                    ? t('toCheckReason.invalidParentheses')
                                    : missingSourcesReason(queued),
                            queuedActions(queued)
                        )}
                        <StreetCandidates
                            municipalityCode={municipalityCode}
                            normalized={queued.normalized}
                            onLink={(kind, candidate) => linkToCandidate(queued, kind, candidate)}
                            onError={onError}
                        />
                    </>,
                    detailsElement
                )}
            {!toCheck &&
                !queued &&
                manual &&
                detailsElement &&
                createPortal(
                    <section className="to-check-details">
                        <h3>{listedCombined(manual).name}</h3>
                        {!manual.confirmed && (
                            <p>
                                {missingSourcesReason({
                                    ...listedCombined(manual),
                                    normalized: manual.normalized,
                                })}
                            </p>
                        )}
                        <ul>
                            {manual.manual_actions.map((action) => (
                                <li key={action}>{action}</li>
                            ))}
                        </ul>
                        {(combinedActions ?? [])
                            .filter((action) => action.when(listedCombined(manual)))
                            .map((action) => (
                                <WaButton
                                    key={action.label}
                                    size="s"
                                    variant="brand"
                                    onClick={() => action.onClick(listedCombined(manual))}
                                >
                                    {action.label}
                                </WaButton>
                            ))}
                        {linkedStreets
                            .filter((linked) => linked.combined_street_id === manual.id)
                            .map((linked) => (
                                <p key={linked.normalized}>
                                    {`${linked.name}: ${t(`combinedStreets.linkLabels.${linked.action}`)} ${linked.target} `}
                                    <WaButton
                                        size="s"
                                        appearance="outlined"
                                        onClick={() => unlink(listedLinked(linked))}
                                    >
                                        {t('common.cancel')}
                                    </WaButton>
                                </p>
                            ))}
                        <StreetLanguageSelect
                            id={manual.id}
                            language={manual.language}
                            onChange={load}
                            onError={onError}
                        />
                    </section>,
                    detailsElement
                )}
            {splitting?.rqrrName && (
                <SplitStreet
                    key={splitting.key}
                    municipalityCode={municipalityCode}
                    normalized={splitting.key}
                    rqrrName={splitting.rqrrName}
                    onSectionsChange={onSectionsChange}
                    onSplit={(result) =>
                        afterSplitAction(result as Omit<StartSummary, 'saved_perfect_matches'>)
                    }
                    onKeep={() => splittingAction('keep')}
                    onSkip={browsing ? () => splittingAction('postpone') : undefined}
                    onCancel={() => {
                        setSplitting(undefined);
                        setBrowsing(false);
                    }}
                    onError={onError}
                />
            )}
            <StreetList
                addressCounts={addressCounts}
                onShow={loadAddressCounts}
                onCountAll={loadAllAddressCounts}
                title={t('combinedStreets.lists.differences')}
                streets={differences}
                onSelect={selectDifference}
                actions={undoSplitActions}
            />
            {summary && (
                <StreetList
                    addressCounts={addressCounts}
                    onShow={(street) => {
                        loadAddressCounts(street);
                        setCheckingKey(street.key);
                    }}
                    onCountAll={loadAllAddressCounts}
                    title={t('combinedStreets.lists.missing')}
                    streets={missingFromSources}
                    onSelect={selectQueued}
                    isSelectable={isLocatable}
                    actions={missingActions}
                />
            )}
            <h3 className="street-group">{t('combinedStreets.groups.reportedOrIgnored')}</h3>
            <StreetList
                addressCounts={addressCounts}
                onShow={loadAddressCounts}
                onCountAll={loadAllAddressCounts}
                title={t('combinedStreets.lists.reported')}
                streets={[
                    ...[
                        ...(summary?.queue ?? []),
                        ...(summary?.osm_mismatched ?? []),
                        ...(summary?.to_check ?? []),
                    ]
                        .filter(
                            (street) =>
                                isReported(street) || reportedKeys.includes(street.normalized)
                        )
                        .map((street) => ({
                            ...listedSummary(street),
                            confirmed: isReported(street),
                        })),
                    ...streets
                        .map(listedCombined)
                        .filter(
                            (street) =>
                                reportedRqrrNames.includes(street.name) ||
                                reportedKeys.includes(street.key)
                        ),
                ]}
                onSelect={(street) =>
                    summary?.queue.some((queued) => queued.normalized === street.key)
                        ? selectQueued(street)
                        : select(street)
                }
                // A reported RQRR street missing from a required source is still to confirm to be combined,
                // as in the list of those missing from a source, which it left once reported
                actions={
                    summary && [
                        {
                            label: t('combinedStreets.actions.confirm'),
                            onClick: confirm,
                            when: (street: ListedStreet) =>
                                !!street.rqrrName &&
                                summary.queue.some((queued) => queued.normalized === street.key),
                        },
                    ]
                }
            />
            <StreetList
                addressCounts={addressCounts}
                onShow={loadAddressCounts}
                onCountAll={loadAllAddressCounts}
                title={t('combinedStreets.lists.postponed')}
                streets={(summary?.queue ?? []).filter(isPostponed).map(listedSummary)}
                onSelect={selectQueued}
            />
            <StreetList
                addressCounts={addressCounts}
                onShow={(street) => {
                    loadAddressCounts(street);
                    setCheckingKey(street.key);
                }}
                onCountAll={loadAllAddressCounts}
                title={t('combinedStreets.lists.ignored')}
                streets={[
                    ...streets.filter((street) => street.is_ignored).map(listedCombined),
                    ...(summary?.queue ?? []).filter(isQoOnly).map((street) => ({
                        ...listedSummary(street),
                        note: t('combinedStreets.qoOnly'),
                    })),
                ]}
                onSelect={select}
            />
            <StreetList
                title={t('combinedStreets.lists.errored')}
                streets={erroredStreets.map(listedErrored)}
                onSelect={select}
                actions={summary && [{ label: t('common.cancel'), onClick: undoError }]}
            />
            <StreetList
                title={t('combinedStreets.lists.linked')}
                streets={linkedStreets.map(listedLinked)}
                onSelect={select}
                actions={summary && [{ label: t('common.cancel'), onClick: unlink }]}
            />
        </section>
    );
};

export default CombinedStreets;
