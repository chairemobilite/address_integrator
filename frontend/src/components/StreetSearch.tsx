import React from 'react';
import { useTranslation } from 'react-i18next';

import { request } from '../socket.js';
import SearchBox from './SearchBox.js';

/** Street name with where to find it, as serialized from `StreetNameLocation` (rust/backend/src/db/rqrr/queries.rs) */
export type StreetNameLocation = {
    name: string;
    municipality_code: number;
    /** A road segment having this name */
    segment_id: number;
    /** Extent of the segments having this name: `[west, south, east, north]` in WGS84 */
    bounds: [number, number, number, number];
};

type Props = {
    municipalityCodes: number[];
    onSelect: (street: StreetNameLocation) => void;
};

/** Search box for the RQRR street names of the municipalities by full or partial name */
const StreetSearch: React.FC<Props> = ({ municipalityCodes, onSelect }) => {
    const { t } = useTranslation();
    // Stable dependency: the array itself is new at each render of the parent
    const codesKey = municipalityCodes.join(',');
    const search = React.useCallback(
        (query: string) =>
            request<StreetNameLocation[]>('rqrr.streetNames', { municipalityCodes, query }),
        [codesKey]
    );
    return (
        <SearchBox
            label={t('streetSearch.label')}
            placeholder={t('streetSearch.placeholder')}
            search={search}
            resultKey={(street) => `${street.name} ${street.municipality_code}`}
            renderResult={(street) => (
                <>
                    {street.name}
                    {municipalityCodes.length > 1 && <small>({street.municipality_code})</small>}
                </>
            )}
            onSelect={onSelect}
        />
    );
};

export default StreetSearch;
