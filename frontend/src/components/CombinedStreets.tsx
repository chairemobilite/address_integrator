import React, { JSX } from 'react';
import { createPortal } from 'react-dom';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaDialog from '@awesome.me/webawesome/dist/react/dialog/index.js';

import { request, socket } from '../socket.js';
import type { FeatureCollection, Point } from 'geojson';

import SplitStreet from './SplitStreet.js';
import StreetCandidates, { type CandidateLink, type StreetCandidate } from './StreetCandidates.js';
import StreetList, { type KeyAddressCounts, type ListedStreet } from './StreetList.js';
import { downloadGeojson } from './downloadGeojson.js';
import { EMPTY_FEATURE_COLLECTION } from '../map/emptyFeatureCollection.js';
import QoReportDialog, { type QoMissingDiscriminator } from './QoReportDialog.js';
import {
    missingSourcesReason,
    streetWithoutDiscriminator,
    toCheckReason,
} from './toCheckReason.js';
import type { StreetNameLocation } from './StreetSearch.js';

/** `MismatchedStreet` (rust/backend/src/db/rqrr/osm_mismatches.rs) */
type MismatchedStreet = {
    source: 'rqrr' | 'osm';
    id: number;
    /** `[west, south, east, north]` in WGS84 */
    bounds: [number, number, number, number];
};

/** RQRR road segment or OSM street to select, and extent to fit on the map */
export type StreetDifference = MismatchedStreet;

/** OSM street (`NamedOsmStreet` in rust/backend/src/db/openstreetmap/named_streets.rs) */
type NamedOsmStreet = Omit<MismatchedStreet, 'source'>;

/** First OSM street to select and property registry points of a street without RQRR, and their extent */
export type StreetLocation = {
    osmId?: number;
    prAddresses: FeatureCollection<Point>;
    bounds: MismatchedStreet['bounds'];
};

/** Extent of all the extents */
const unionBounds = (all: MismatchedStreet['bounds'][]): MismatchedStreet['bounds'] =>
    all.reduce(([w, s, e, n], [w2, s2, e2, n2]) => [
        Math.min(w, w2),
        Math.min(s, s2),
        Math.max(e, e2),
        Math.max(n, n2),
    ]);

/** Fields used here of `CombinedStreet` (rust/shared/src/types/combined_streets.rs) */
export type CombinedStreet = {
    id: number;
    normalized: string;
    corrected: string | null;
    rqrr_name: string | null;
    is_in_rqrr: boolean;
    is_in_pr: boolean;
    is_in_osm: boolean;
    is_in_qo: boolean;
    is_in_dgeq: boolean;
    is_ignored: boolean;
    /** Complete: in RQRR, PR and OSM, without RQRR/OSM difference (`is_complete`) */
    confirmed: boolean;
    /** Normalized name of the split street, for a section with a discriminator to propose to the RQRR */
    split_from: string | null;
    /** Actions of the user on the street, in French (`get_manual_actions`) */
    manual_actions: string[];
};

/** `StreetSummary` of the validation session (rust/backend/src/cli/street_validation/session.rs) */
type StreetSummary = {
    normalized: string;
    name: string;
    rqrr_name: string | null;
    sources: string[];
};

/** Rows deleted by `combinedStreets.reset` (rust/backend/src/db/combined/reset.rs) */
type ResetCounts = { streets: number; validations: number; addresses: number };

/** Fields used here of the `streetValidation.start` summary (rust/backend/src/api/street_validation.rs) */
type StartSummary = {
    saved_perfect_matches: number;
    /** In all the required sources, but differing between RQRR and OSM, not combined yet */
    osm_mismatched: StreetSummary[];
    /** In all the required sources, but in several parts or with an ambiguous discriminator */
    to_check: StreetSummary[];
    /** Not in all the required sources */
    queue: StreetSummary[];
};

/** Source abbreviations shown for each combined street, in display order */
const SOURCE_FLAGS: [string, keyof CombinedStreet][] = [
    ['RQRR', 'is_in_rqrr'],
    ['PR', 'is_in_pr'],
    ['OSM', 'is_in_osm'],
    ['QO', 'is_in_qo'],
    ['DGEQ', 'is_in_dgeq'],
];

/**
 * Abbreviations of the sources containing the combined street
 * @param street Combined street
 * @returns Source abbreviations, e.g. `['RQRR', 'PR', 'OSM']`
 */
export const combinedStreetSources = (street: CombinedStreet): string[] =>
    SOURCE_FLAGS.filter(([, flag]) => street[flag]).map(([abbreviation]) => abbreviation);

const listedCombined = (street: CombinedStreet): ListedStreet => ({
    key: street.normalized,
    // The corrected name has the discriminators added by hand, which the RQRR name has not
    name: street.corrected ?? street.rqrr_name ?? street.normalized,
    rqrrName: street.rqrr_name,
    sources: combinedStreetSources(street),
    confirmed: street.confirmed,
    manual: street.manual_actions.length > 0,
    splitFrom: street.split_from,
});

const listedSummary = (street: StreetSummary): ListedStreet => ({
    key: street.normalized,
    name: street.name,
    rqrrName: street.rqrr_name,
    sources: street.sources,
});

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
    /** Incremented when the street is deselected on the map, which empties the details of the left panel */
    deselectVersion: number;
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
 * @param props.deselectVersion Incremented when the street is deselected on the map
 * @param props.detailsElement Element of the left panel for the details of the clicked street to check
 * @param props.onError Called with the server error message
 */
/** Street linked to another name by the user (`combinedStreets.linked`) */
type LinkedStreet = {
    normalized: string;
    action: 'replace' | 'add_alternate' | 'edit';
    /** Names of the street and of its target (or its correction) */
    name: string;
    target: string;
};

const LINK_LABELS: Record<LinkedStreet['action'], string> = {
    replace: 'Remplacée par',
    add_alternate: 'Nom alternatif de',
    edit: 'Corrigée en',
};

const CombinedStreets = ({
    municipalityCode,
    municipalityName,
    onSelect,
    onSelectDifference,
    onLocate,
    onSectionsChange,
    ignoredVersion,
    deselectVersion,
    detailsElement,
    onError,
}: CombinedStreetsProps): JSX.Element => {
    const [streets, setStreets] = React.useState<CombinedStreet[]>([]);
    // Progress message while the validation runs, undefined otherwise
    const [progress, setProgress] = React.useState<string>();
    const [summary, setSummary] = React.useState<StartSummary>();
    // Street of the "À vérifier" list being split into sections
    const [splitting, setSplitting] = React.useState<ListedStreet>();
    // What the reset would delete while its confirmation dialog is open, and the reset result
    const [resetCounts, setResetCounts] = React.useState<ResetCounts>();
    const [resetMessage, setResetMessage] = React.useState<string>();
    // Odonymie Québec odonyms reported to the Commission de toponymie, and the one being reported
    const [qoReports, setQoReports] = React.useState<string[]>([]);
    const [reportingQo, setReportingQo] = React.useState<QoMissingDiscriminator>();
    // Street of the "À vérifier" or "Pas dans RQRR, PR et OSM" list clicked, with its reason in the left
    // panel
    const [checkingKey, setCheckingKey] = React.useState<string>();
    React.useEffect(() => setCheckingKey(undefined), [deselectVersion]);

    // Streets replaced, added as alternate name or corrected by the user, whose action can be undone
    const [linkedStreets, setLinkedStreets] = React.useState<LinkedStreet[]>([]);

    const load = React.useCallback(
        () =>
            Promise.all([
                request<CombinedStreet[]>('combinedStreets.list', municipalityCode).then(
                    setStreets
                ),
                request<LinkedStreet[]>('combinedStreets.linked', municipalityCode).then(
                    setLinkedStreets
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
    const isReportedRqrr = (street: StreetSummary) =>
        !!street.rqrr_name && reportedRqrrNames.includes(street.rqrr_name);
    // Summary of the last validation, to show the lists without running the validation again
    React.useEffect(() => {
        setSummary(undefined);
        request<StartSummary | null>('streetValidation.summary', municipalityCode)
            .then((saved) => setSummary(saved ?? undefined))
            .catch((e: Error) => onError(e.message));
    }, [municipalityCode]);

    const validate = () => {
        setProgress('Démarrage…');
        socket.on('streetValidation.progress', setProgress);
        request<StartSummary>('streetValidation.start', municipalityCode)
            .then((result) => {
                setSummary(result);
                return load();
            })
            .catch((e: Error) => onError(e.message))
            .finally(() => {
                socket.off('streetValidation.progress', setProgress);
                setProgress(undefined);
            });
    };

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

    // Reason of the street to check and its Odonymie Québec report, shown in the left panel
    const toCheckDetails = (street: StreetSummary, reason: string) => {
        const listed = listedSummary(street);
        const reported = isQoReported(listed);
        return (
            <section className="to-check-details">
                <h3>{street.name}</h3>
                <p>{reason}</p>
                {reported && <p>Signalé à OQ.</p>}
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
                        {reported ? 'Annuler le signalement OQ' : 'Signaler à OQ'}
                    </WaButton>
                )}
            </section>
        );
    };

    // Delete all the combined streets of the municipality, with their validations and changes, after a
    // confirmation dialog giving what will be deleted (to redo the validation, e.g. for tests)
    const askReset = () =>
        request<ResetCounts>('combinedStreets.resetCounts', municipalityCode)
            .then(setResetCounts)
            .catch((e: Error) => onError(e.message));
    const reset = () => {
        setResetCounts(undefined);
        setResetMessage('Réinitialisation…');
        request<number>('combinedStreets.reset', municipalityCode)
            .then((deleted) => {
                setSummary(undefined);
                setSplitting(undefined);
                setResetMessage(`${deleted} rues combinées supprimées`);
                return load();
            })
            .catch((e: Error) => {
                setResetMessage(undefined);
                onError(e.message);
            });
    };

    // An action returns the updated summary, without the perfect matches saved at start
    const updateSummary = (result: Omit<StartSummary, 'saved_perfect_matches'>) => {
        setSummary((current) => current && { ...current, ...result });
        return load();
    };

    // The user confirms that the street is legit: it is kept and combined
    const confirm = (street: ListedStreet) =>
        request<Omit<StartSummary, 'saved_perfect_matches'>>('streetValidation.action', {
            normalized: street.key,
            action: 'keep',
        })
            .then(updateSummary)
            .catch((e: Error) => onError(e.message));

    // The street is ignored in the municipality, e.g. an old name or an island without street
    const ignore = (street: ListedStreet) =>
        request<Omit<StartSummary, 'saved_perfect_matches'>>('streetValidation.action', {
            normalized: street.key,
            action: 'ignoreMunicipality',
        })
            .then(updateSummary)
            .catch((e: Error) => onError(e.message));

    // The street is combined with the chosen candidate: replaced by it, or added as its alternate name
    const linkToCandidate = (
        street: StreetSummary,
        kind: CandidateLink,
        candidate: StreetCandidate
    ) =>
        request<Omit<StartSummary, 'saved_perfect_matches'>>('streetValidation.action', {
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
            normalized: street.key,
            action: 'unlink',
        })
            .then(updateSummary)
            .catch((e: Error) => onError(e.message));

    // The sections of the split street are deleted, the street is to check (and split) again
    const unsplit = (street: ListedStreet) =>
        request<Omit<StartSummary, 'saved_perfect_matches'>>('streetValidation.action', {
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

    // The RQRR names are searched with the street search, which also gives the segments extent. A section
    // of a split street is found by its name (with its discriminator), the others by their RQRR name.
    const select = ({ name, rqrrName }: ListedStreet) =>
        request<StreetNameLocation[]>('rqrr.streetNames', {
            municipalityCodes: [municipalityCode],
            query: rqrrName,
        })
            .then((found) => {
                const street =
                    found.find((s) => s.name === name) ?? found.find((s) => s.name === rqrrName);
                if (street) {
                    onSelect(street);
                } else {
                    onError(`Rue RQRR introuvable : ${rqrrName}`);
                }
            })
            .catch((e: Error) => onError(e.message));

    // A street of the differences list selects its first RQRR segment or OSM street differing from the
    // other source and fits all of them, often away from its RQRR segments (e.g. an OSM street named like
    // it over a RQRR segment named otherwise)
    const selectDifference = (street: ListedStreet) => {
        const name = street.splitFrom ? street.name : street.rqrrName;
        request<MismatchedStreet[]>('rqrr.mismatchedStreets', { municipalityCode, name })
            .then((found) => {
                if (found.length === 0) {
                    select(street);
                    return;
                }
                const bounds = unionBounds(found.map((street) => street.bounds));
                onSelectDifference({ source: found[0].source, id: found[0].id, bounds });
            })
            .catch((e: Error) => onError(e.message));
    };

    const byKey = (street: StreetSummary) => street.normalized === checkingKey;
    const toCheck = summary?.to_check.find(byKey);
    const queued = summary?.queue.find(byKey);
    const manual = streets.find((street) => street.normalized === checkingKey);
    const combined = streets.filter((street) => !street.is_ignored);
    const selectQueued = (street: ListedStreet) => {
        setCheckingKey(street.key);
        return street.rqrrName ? select(street) : locate(street);
    };
    // A street without RQRR segment is shown with its OSM streets and property registry points
    const locate = ({ name, sources }: ListedStreet) => {
        const named = { municipalityCode, name };
        Promise.all([
            sources.includes('OSM')
                ? request<NamedOsmStreet[]>('osm.namedStreets', named)
                : Promise.resolve([]),
            sources.includes('PR')
                ? request<FeatureCollection<Point>>('propertyRegistry.namedStreetAddresses', named)
                : Promise.resolve(EMPTY_FEATURE_COLLECTION as FeatureCollection<Point>),
        ])
            .then(([osmStreets, prAddresses]) => {
                const all = [
                    ...osmStreets.map((street) => street.bounds),
                    ...prAddresses.features.map(
                        ({
                            geometry: {
                                coordinates: [x, y],
                            },
                        }) => [x, y, x, y] as MismatchedStreet['bounds']
                    ),
                ];
                if (all.length === 0) {
                    onError(`Rue introuvable sur la carte : ${name}`);
                    return;
                }
                onLocate({ osmId: osmStreets[0]?.id, prAddresses, bounds: unionBounds(all) });
            })
            .catch((e: Error) => onError(e.message));
    };
    // A street of the lists to correct can be shown when in RQRR, OSM or the property registry
    const isLocatable = (street: ListedStreet) =>
        !!street.rqrrName || street.sources.includes('OSM') || street.sources.includes('PR');
    return (
        <section className="combined-streets">
            <h2>Rues de {municipalityName}</h2>
            <WaButton size="s" loading={progress !== undefined} onClick={validate}>
                {summary ? 'Revalider les rues' : 'Valider les rues'}
            </WaButton>
            <WaButton size="s" appearance="outlined" onClick={exportReports}>
                Exporter les signalements RQRR (GeoJSON)
            </WaButton>
            <WaButton size="s" appearance="outlined" onClick={exportQoReports}>
                Exporter les signalements OQ (GeoJSON)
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
            <WaButton
                size="s"
                variant="danger"
                disabled={progress !== undefined}
                onClick={askReset}
            >
                Réinitialiser les noms de rue et les changements
            </WaButton>
            {resetMessage && <p>{resetMessage}</p>}
            <WaDialog
                label={`Réinitialiser ${municipalityName} ?`}
                open={resetCounts !== undefined}
                onWaAfterHide={() => setResetCounts(undefined)}
            >
                {resetCounts && (
                    <p>
                        {resetCounts.streets} rues combinées, {resetCounts.validations} validations
                        (CLI comprises) et {resetCounts.addresses} adresses combinées seront
                        supprimées, ainsi que les scissions, discriminants ajoutés et liens
                        d’adresses. Cette action est irréversible.
                    </p>
                )}
                <WaButton slot="footer" size="s" variant="danger" onClick={reset}>
                    Supprimer
                </WaButton>
                <WaButton
                    slot="footer"
                    size="s"
                    appearance="plain"
                    onClick={() => setResetCounts(undefined)}
                >
                    Annuler
                </WaButton>
            </WaDialog>
            {progress && <p>{progress}</p>}
            {summary && <p>{summary.saved_perfect_matches} rues ajoutées (RQRR, PR et OSM)</p>}
            <h3 className="street-group">Confirmées et/ou corrigées</h3>
            <StreetList
                addressCounts={addressCounts}
                onShow={loadAddressCounts}
                onCountAll={loadAllAddressCounts}
                title="Rues combinées"
                streets={combined
                    .filter((street) => street.confirmed || street.manual_actions.length > 0)
                    .map(listedCombined)}
                onSelect={select}
                onManualClick={(street) => setCheckingKey(street.key)}
            />
            <h3 className="street-group">À confirmer ou corriger</h3>
            {summary && (
                <StreetList
                    addressCounts={addressCounts}
                    onShow={loadAddressCounts}
                    onCountAll={loadAllAddressCounts}
                    title="À vérifier : plusieurs parties ou discriminant ambigu"
                    streets={summary.to_check.map(listedSummary)}
                    onSelect={(street) => {
                        setCheckingKey(street.key);
                        select(street);
                    }}
                    actions={[
                        { label: 'Confirmer', onClick: confirm },
                        { label: 'Scinder', onClick: split },
                    ]}
                />
            )}
            {summary &&
                toCheck &&
                detailsElement &&
                createPortal(
                    toCheckDetails(toCheck, toCheckReason(toCheck, summary.queue)),
                    detailsElement
                )}
            {queued &&
                detailsElement &&
                createPortal(
                    <>
                        {toCheckDetails(
                            queued,
                            isReportedRqrr(queued)
                                ? 'Tronçons signalés au MTMD : rien d’autre à faire'
                                : missingSourcesReason(queued)
                        )}
                        {!isReportedRqrr(queued) && (
                            <StreetCandidates
                                normalized={queued.normalized}
                                onLink={(kind, candidate) =>
                                    linkToCandidate(queued, kind, candidate)
                                }
                                onError={onError}
                            />
                        )}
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
                    onSplit={(result) => {
                        setSplitting(undefined);
                        updateSummary(result as Omit<StartSummary, 'saved_perfect_matches'>);
                    }}
                    onCancel={() => setSplitting(undefined)}
                    onError={onError}
                />
            )}
            <StreetList
                addressCounts={addressCounts}
                onShow={loadAddressCounts}
                onCountAll={loadAllAddressCounts}
                title="Différences RQRR / OSM (géométrie ou discriminant)"
                streets={[
                    ...combined
                        .filter((street) => !street.confirmed && street.manual_actions.length === 0)
                        .map(listedCombined),
                    ...(summary?.osm_mismatched ?? []).map(listedSummary),
                ]}
                onSelect={selectDifference}
                actions={
                    summary && [
                        {
                            label: 'Défaire',
                            onClick: unsplit,
                            when: (street) => !!street.splitFrom,
                        },
                    ]
                }
            />
            {summary && (
                <StreetList
                    addressCounts={addressCounts}
                    onShow={(street) => {
                        loadAddressCounts(street);
                        setCheckingKey(street.key);
                    }}
                    onCountAll={loadAllAddressCounts}
                    title="Pas dans RQRR, PR et OSM"
                    streets={summary.queue
                        .filter((street) => !isReportedRqrr(street) && !isQoOnly(street))
                        .map(listedSummary)}
                    onSelect={selectQueued}
                    isSelectable={isLocatable}
                    // A RQRR street missing from a source, e.g. the property registry, is combined once
                    // confirmed
                    actions={[
                        {
                            label: 'Confirmer',
                            onClick: confirm,
                            when: (street) => !!street.rqrrName,
                        },
                        {
                            label: 'Ignorer',
                            onClick: ignore,
                            when: (street) => !street.rqrrName,
                        },
                    ]}
                />
            )}
            <h3 className="street-group">Signalées ou ignorées</h3>
            <StreetList
                addressCounts={addressCounts}
                onShow={loadAddressCounts}
                onCountAll={loadAllAddressCounts}
                title="Signalées au MTMD"
                streets={[
                    ...(summary?.queue ?? []).filter(isReportedRqrr).map((street) => ({
                        ...listedSummary(street),
                        confirmed: true,
                    })),
                    ...streets
                        .map(listedCombined)
                        .filter((street) => reportedRqrrNames.includes(street.name)),
                ]}
                onSelect={(street) =>
                    summary?.queue.some((queued) => queued.normalized === street.key)
                        ? selectQueued(street)
                        : select(street)
                }
            />
            <StreetList
                addressCounts={addressCounts}
                onShow={(street) => {
                    loadAddressCounts(street);
                    setCheckingKey(street.key);
                }}
                onCountAll={loadAllAddressCounts}
                title="Rues ignorées"
                streets={[
                    ...streets.filter((street) => street.is_ignored).map(listedCombined),
                    ...(summary?.queue ?? []).filter(isQoOnly).map((street) => ({
                        ...listedSummary(street),
                        note: 'Seulement dans OQ : ignorée automatiquement, sans être enregistrée',
                    })),
                ]}
                onSelect={select}
            />
            <StreetList
                title="Rues remplacées ou corrigées"
                streets={linkedStreets.map((street) => ({
                    key: street.normalized,
                    name: street.name,
                    sources: [],
                    rqrrName: null,
                    note: `${LINK_LABELS[street.action]} ${street.target}`,
                }))}
                onSelect={select}
                actions={summary && [{ label: 'Annuler', onClick: unlink }]}
            />
        </section>
    );
};

export default CombinedStreets;
