import React from 'react';
import { useTranslation } from 'react-i18next';

import { request } from '../socket.js';
import SearchBox from './SearchBox.js';

/** Municipality as serialized by rust/backend/src/db/quebec_municipalities/queries.rs */
export type Municipality = { id: number; code_int: number; name: string };

const search = (query: string) => request<Municipality[]>('municipalities.search', query);

type Props = { onSelect: (municipality: Municipality) => void };

/** Search box for a municipality by code or by full or partial name */
const MunicipalitySearch: React.FC<Props> = ({ onSelect }) => {
    const { t } = useTranslation();
    return (
        <SearchBox
            label={t('municipalitySearch.label')}
            placeholder={t('municipalitySearch.placeholder')}
            search={search}
            resultKey={(municipality) => municipality.id}
            renderResult={(municipality) => (
                <>
                    {municipality.name} <small>({municipality.code_int})</small>
                </>
            )}
            onSelect={onSelect}
        />
    );
};

export default MunicipalitySearch;
