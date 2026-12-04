import React, { JSX } from 'react';
import { useTranslation } from 'react-i18next';

import { request } from '../socket.js';

/** `AddressCounts` (rust/backend/src/db/combined/address_counts.rs), null when not matched */
type Counts = {
    name: string;
    combined: boolean;
    dgeq: number | null;
    pr: number | null;
    rqa: number | null;
    oda: number | null;
};

const SOURCES: [string, keyof Counts][] = [
    ['DGEQ', 'dgeq'],
    ['PR', 'pr'],
    ['RQA', 'rqa'],
    ['ODA', 'oda'],
];

type AddressCountsProps = {
    source: 'rqrr' | 'osm';
    id: number;
    onError: (message: string) => void;
};

/**
 * Number of addresses of the combined street of the selected street in each source, "?" when the combined
 * street has no name in the source (not matched, the real count is unknown)
 * @param props.source Source of the selected street
 * @param props.id Id of the RQRR road segment or of the OSM street
 * @param props.onError Called with the server error message
 */
const AddressCounts = ({ source, id, onError }: AddressCountsProps): JSX.Element | null => {
    const { t } = useTranslation();
    const [counts, setCounts] = React.useState<Counts[]>([]);

    React.useEffect(() => {
        setCounts([]);
        // Ignore responses of streets replaced by a newer one
        let current = true;
        request<Counts[]>('combinedStreets.addressCounts', { source, id })
            .then((found) => current && setCounts(found))
            .catch((e: Error) => onError(e.message));
        return () => {
            current = false;
        };
    }, [source, id]);

    if (counts.length === 0) {
        return null;
    }
    return (
        <div className="street-components">
            <table>
                <thead>
                    <tr>
                        <th>{t('addressCounts.addresses')}</th>
                        {SOURCES.map(([label]) => (
                            <th key={label}>{label}</th>
                        ))}
                    </tr>
                </thead>
                <tbody>
                    {counts.map((street) => (
                        <tr key={street.name}>
                            <td
                                title={street.combined ? undefined : t('addressCounts.notCombined')}
                            >
                                {street.name}
                            </td>
                            {SOURCES.map(([label, key]) => (
                                <td key={label}>{street[key] ?? '?'}</td>
                            ))}
                        </tr>
                    ))}
                </tbody>
            </table>
        </div>
    );
};

export default AddressCounts;
