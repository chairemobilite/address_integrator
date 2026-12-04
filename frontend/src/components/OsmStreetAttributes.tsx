import React from 'react';
import { useTranslation } from 'react-i18next';

import { request } from '../socket.js';
import AttributesTable from './AttributesTable.js';
import ParsedStreetsTable, { type ParsedStreet } from './ParsedStreetsTable.js';

/** OSM street as returned by `osm.street` */
type OsmStreet = {
    /** `[column, value]` pairs in the OSM streets table column order */
    attributes: [string, unknown][];
    /** Parsed `name`, `name:left` and `name:right` tags, when present */
    streets: { tag: string; street: ParsedStreet }[];
};

type Props = {
    /** Id of the street in the OSM streets table */
    streetId: number;
    onError: (message: string) => void;
};

/** Colored names of an OSM street, always visible, above a collapsible table of all its attributes */
const OsmStreetAttributes: React.FC<Props> = ({ streetId, onError }) => {
    const { t } = useTranslation();
    const [street, setStreet] = React.useState<OsmStreet>();

    React.useEffect(() => {
        // Ignore responses of streets replaced by a newer one
        let current = true;
        setStreet(undefined);
        request<OsmStreet | null>('osm.street', streetId)
            .then((found) => current && setStreet(found ?? undefined))
            .catch((e: Error) => onError(e.message));
        return () => {
            current = false;
        };
    }, [streetId, onError]);

    const osmId = street?.attributes.find(([column]) => column === 'osm_id')?.[1];
    return (
        <>
            {street?.streets.map(({ tag, street: parsed }) => (
                <ParsedStreetsTable key={tag} streets={[parsed]} caption={tag} />
            ))}
            {typeof osmId === 'string' && (
                <p>
                    <a
                        href={`https://www.openstreetmap.org/${osmId}`}
                        target="_blank"
                        rel="noreferrer"
                    >
                        {t('osmStreetAttributes.onOsm', { id: osmId })}
                    </a>
                </p>
            )}
            <AttributesTable
                summary={t('osmStreetAttributes.attributes')}
                attributes={street?.attributes ?? []}
            />
        </>
    );
};

export default OsmStreetAttributes;
