import React, { JSX } from 'react';
import { useTranslation } from 'react-i18next';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';

import { request } from '../socket.js';
import type { StreetSummary } from './combinedStreetModels.js';
import SearchBox from './SearchBox.js';

/** `Candidate` (rust/backend/src/cli/street_validation/session.rs): potential match of a street */
type StreetCandidate = {
    normalized: string;
    name: string;
    sources: string[];
    core_similarity: number;
    global_similarity: number;
};

/** How the street is linked to the candidate, as the `replace` and `addAlternate` validation actions */
export type CandidateLink = 'replace' | 'addAlternate';

/** Number of candidates shown, the most similar first */
const SHOWN_CANDIDATES = 10;

type StreetCandidatesProps = {
    /** Code of the municipality of the street */
    municipalityCode: number;
    /** Normalized name of the street to match */
    normalized: string;
    /** Called with the link and the normalized name of the chosen street, the street being combined with it.
     * `similarity`: core and global similarities (%) of a proposed street, undefined for a street found by
     * its name */
    onLink: (
        link: CandidateLink,
        target: string,
        similarity?: [number, number]
    ) => Promise<unknown>;
    onError: (message: string) => void;
};

/**
 * Streets proposed to combine with the street, as in the validation CLI: its name is replaced by the
 * candidate name, or added as an alternate name of the candidate. Another street of the municipality can
 * be searched by its name, when none of them is right.
 * @param props.municipalityCode Code of the municipality of the street
 * @param props.normalized Normalized name of the street to match
 * @param props.onLink Called with the link, the chosen street and its similarity when it is proposed
 * @param props.onError Called with the server error message
 */
const StreetCandidates = ({
    municipalityCode,
    normalized,
    onLink,
    onError,
}: StreetCandidatesProps): JSX.Element => {
    const { t } = useTranslation();
    const [candidates, setCandidates] = React.useState<StreetCandidate[]>([]);
    // Link and chosen street waiting for the server
    const [linking, setLinking] = React.useState<string>();

    React.useEffect(() => {
        setCandidates([]);
        // Ignore responses of streets replaced by a newer one
        let current = true;
        request<{ candidates: StreetCandidate[] }>('streetValidation.street', {
            municipalityCode,
            normalized,
        })
            .then((street) => current && setCandidates(street.candidates))
            .catch((e: Error) => onError(e.message));
        return () => {
            current = false;
        };
    }, [municipalityCode, normalized]);

    const search = React.useCallback(
        (query: string) =>
            request<StreetSummary[]>('streetValidation.search', { municipalityCode, query }).then(
                (found) => found.filter((street) => street.normalized !== normalized)
            ),
        [municipalityCode, normalized]
    );

    const link = (kind: CandidateLink, target: string, similarity?: [number, number]) => {
        setLinking(`${kind} ${target}`);
        onLink(kind, target, similarity).finally(() => setLinking(undefined));
    };

    // Name and sources of a proposed or found street, and the buttons to combine the street with it
    const renderStreet = (
        found: Pick<StreetSummary, 'normalized' | 'name' | 'sources'>,
        similarity?: [number, number]
    ) => (
        <>
            <span>
                {found.name} <small>{found.sources.join(' ')}</small>
            </span>
            {similarity && (
                <small title={t('streetCandidates.similarity')}>
                    {similarity[0]} % / {similarity[1]} %
                </small>
            )}
            <WaButton
                size="s"
                appearance="outlined"
                disabled={linking !== undefined}
                loading={linking === `replace ${found.normalized}`}
                onClick={() => link('replace', found.normalized, similarity)}
            >
                {t('streetCandidates.replace')}
            </WaButton>
            <WaButton
                size="s"
                appearance="plain"
                disabled={linking !== undefined}
                loading={linking === `addAlternate ${found.normalized}`}
                onClick={() => link('addAlternate', found.normalized, similarity)}
            >
                {t('streetCandidates.addAlternate')}
            </WaButton>
        </>
    );

    return (
        <div className="street-candidates">
            {candidates.length > 0 && (
                <>
                    <h4>{t('streetCandidates.title')}</h4>
                    <ul>
                        {candidates.slice(0, SHOWN_CANDIDATES).map((candidate) => (
                            <li key={candidate.normalized}>
                                {renderStreet(candidate, [
                                    candidate.core_similarity,
                                    candidate.global_similarity,
                                ])}
                            </li>
                        ))}
                    </ul>
                </>
            )}
            {/* The key clears the search when another street is selected */}
            <SearchBox
                key={normalized}
                label={t('streetCandidates.search')}
                placeholder={t('streetSearch.placeholder')}
                search={search}
                resultKey={(street) => street.normalized}
                renderResult={(street) => renderStreet(street)}
                noResult={t('streetCandidates.noResult')}
            />
        </div>
    );
};

export default StreetCandidates;
