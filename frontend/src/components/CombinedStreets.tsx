import React, { JSX } from 'react';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaDialog from '@awesome.me/webawesome/dist/react/dialog/index.js';

import { request, socket } from '../socket.js';
import type { FeatureCollection } from 'geojson';

import SplitStreet from './SplitStreet.js';
import StreetList, { type ListedStreet } from './StreetList.js';
import { toCheckReason } from './toCheckReason.js';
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
    /** Called with the sections of the street being split, to show on the map */
    onSectionsChange: (sections: FeatureCollection | undefined) => void;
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
 * @param props.onSectionsChange Called with the sections of the street being split
 * @param props.onError Called with the server error message
 */
const CombinedStreets = ({
    municipalityCode,
    municipalityName,
    onSelect,
    onSelectDifference,
    onSectionsChange,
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

    const load = React.useCallback(
        () =>
            request<CombinedStreet[]>('combinedStreets.list', municipalityCode)
                .then(setStreets)
                .catch((e: Error) => onError(e.message)),
        [municipalityCode]
    );
    React.useEffect(() => {
        load();
    }, [load]);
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
        request<FeatureCollection>('rqrr.reportsGeojson', municipalityCode)
            .then((reports) => {
                const url = URL.createObjectURL(
                    new Blob([JSON.stringify(reports)], { type: 'application/geo+json' })
                );
                const link = document.createElement('a');
                link.href = url;
                link.download = `rqrr-signalements-${municipalityCode}.geojson`;
                link.click();
                URL.revokeObjectURL(url);
            })
            .catch((e: Error) => onError(e.message));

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
                const bounds = found
                    .slice(1)
                    .reduce<
                        MismatchedStreet['bounds']
                    >(([w, s, e, n], { bounds: [w2, s2, e2, n2] }) => [Math.min(w, w2), Math.min(s, s2), Math.max(e, e2), Math.max(n, n2)], found[0].bounds);
                onSelectDifference({ source: found[0].source, id: found[0].id, bounds });
            })
            .catch((e: Error) => onError(e.message));
    };

    const combined = streets.filter((street) => !street.is_ignored);
    return (
        <section className="combined-streets">
            <h2>Rues de {municipalityName}</h2>
            <WaButton size="s" loading={progress !== undefined} onClick={validate}>
                {summary ? 'Revalider les rues' : 'Valider les rues'}
            </WaButton>
            <WaButton size="s" appearance="outlined" onClick={exportReports}>
                Exporter les signalements RQRR (GeoJSON)
            </WaButton>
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
            <StreetList
                title="Rues combinées confirmées"
                streets={combined.filter((street) => street.confirmed).map(listedCombined)}
                onSelect={select}
            />
            {summary && (
                <StreetList
                    title="À vérifier : plusieurs parties ou discriminant ambigu"
                    streets={summary.to_check.map((street) => ({
                        ...listedSummary(street),
                        note: toCheckReason(street, summary.queue),
                    }))}
                    onSelect={select}
                    actions={[
                        { label: 'Confirmer', onClick: confirm },
                        { label: 'Scinder', onClick: split },
                    ]}
                />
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
                title="Différences RQRR / OSM (géométrie ou discriminant)"
                streets={[
                    ...combined.filter((street) => !street.confirmed).map(listedCombined),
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
                    title="Pas dans RQRR, PR et OSM"
                    streets={summary.queue.map(listedSummary)}
                    onSelect={select}
                />
            )}
            <StreetList
                title="Rues ignorées"
                streets={streets.filter((street) => street.is_ignored).map(listedCombined)}
                onSelect={select}
            />
        </section>
    );
};

export default CombinedStreets;
