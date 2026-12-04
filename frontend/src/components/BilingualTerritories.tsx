import React, { JSX } from 'react';
import { Trans } from 'react-i18next';
import { request } from '../socket.js';

/** Commission de toponymie list of the territories recognized under article 29.1 of the Charte de la langue française */
const ARTICLE_29_1_URL =
    'https://toponymie.gouv.qc.ca/ct/toponymie-municipale/municipalites-arrondissements/article-29-1.aspx';

type BilingualTerritoriesProps = {
    /** Codes of the selected municipalities */
    municipalityCodes: number[];
    onError: (message: string) => void;
};

/**
 * Notice listing the selected municipalities and arrondissements recognized under article 29.1, whose street
 * names may also be displayed in another language than French. Renders nothing when there are none.
 * @param props.municipalityCodes Codes of the selected municipalities
 * @param props.onError Called with the server error message
 */
const BilingualTerritories = ({
    municipalityCodes,
    onError,
}: BilingualTerritoriesProps): JSX.Element | null => {
    const [names, setNames] = React.useState<string[]>([]);
    const codesKey = municipalityCodes.join(',');

    React.useEffect(() => {
        // Ignore responses of selections replaced by a newer one
        let cancelled = false;
        Promise.all(
            municipalityCodes.map((code) => request<string[]>('municipalities.bilingual', code))
        )
            .then((results) => !cancelled && setNames(results.flat()))
            .catch((e: Error) => onError(e.message));
        return () => {
            cancelled = true;
        };
    }, [codesKey]);

    if (names.length === 0) {
        return null;
    }
    return (
        <p className="bilingual-territories">
            <Trans
                i18nKey="bilingualTerritories.recognized"
                values={{ names: names.join(', ') }}
                components={{
                    article: <a href={ARTICLE_29_1_URL} target="_blank" rel="noreferrer" />,
                }}
            />
        </p>
    );
};

export default BilingualTerritories;
