import React, { JSX } from 'react';
import { useTranslation } from 'react-i18next';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';

import { request } from '../socket.js';

/** `Candidate` (rust/backend/src/cli/street_validation/session.rs): potential match of a street */
export type StreetCandidate = {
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
    /** Called with the link and the chosen candidate, the street being combined with it */
    onLink: (link: CandidateLink, candidate: StreetCandidate) => Promise<unknown>;
    onError: (message: string) => void;
};

/**
 * Streets proposed to combine with the street, as in the validation CLI: its name is replaced by the
 * candidate name, or added as an alternate name of the candidate
 * @param props.municipalityCode Code of the municipality of the street
 * @param props.normalized Normalized name of the street to match
 * @param props.onLink Called with the link and the chosen candidate
 * @param props.onError Called with the server error message
 */
const StreetCandidates = ({
    municipalityCode,
    normalized,
    onLink,
    onError,
}: StreetCandidatesProps): JSX.Element | null => {
    const { t } = useTranslation();
    const [candidates, setCandidates] = React.useState<StreetCandidate[]>([]);
    // Candidate and link waiting for the server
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

    const link = (kind: CandidateLink, candidate: StreetCandidate) => {
        setLinking(`${kind} ${candidate.normalized}`);
        onLink(kind, candidate).finally(() => setLinking(undefined));
    };

    if (candidates.length === 0) {
        return null;
    }
    return (
        <div className="street-candidates">
            <h4>{t('streetCandidates.title')}</h4>
            <ul>
                {candidates.slice(0, SHOWN_CANDIDATES).map((candidate) => (
                    <li key={candidate.normalized}>
                        <span>
                            {candidate.name} <small>{candidate.sources.join(' ')}</small>
                        </span>
                        <small title={t('streetCandidates.similarity')}>
                            {candidate.core_similarity} % / {candidate.global_similarity} %
                        </small>
                        <WaButton
                            size="s"
                            appearance="outlined"
                            disabled={linking !== undefined}
                            loading={linking === `replace ${candidate.normalized}`}
                            onClick={() => link('replace', candidate)}
                        >
                            {t('streetCandidates.replace')}
                        </WaButton>
                        <WaButton
                            size="s"
                            appearance="plain"
                            disabled={linking !== undefined}
                            loading={linking === `addAlternate ${candidate.normalized}`}
                            onClick={() => link('addAlternate', candidate)}
                        >
                            {t('streetCandidates.addAlternate')}
                        </WaButton>
                    </li>
                ))}
            </ul>
        </div>
    );
};

export default StreetCandidates;
