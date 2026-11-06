import React, { JSX } from 'react';
import type { FeatureCollection, Point } from 'geojson';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaDialog from '@awesome.me/webawesome/dist/react/dialog/index.js';

import { request } from '../socket.js';
import { downloadText } from './downloadGeojson.js';
import { prReportsSql } from './prReportsSql.js';

/**
 * Button opening a dialog with the SQL update of the corrected property registry of the Chaire Mobilité (not the
 * MAMH one) built from the property registry reports of the municipality (see `prReportsSql`), to copy in the
 * clipboard or download as a .sql file
 * @param props.municipalityCode Code of the municipality
 * @param props.onError Called with the message of a failed request or copy
 */
const PrReportsSqlDialog = ({
    municipalityCode,
    onError,
}: {
    municipalityCode: number;
    onError: (message: string) => void;
}): JSX.Element => {
    // SQL update shown in the dialog, closed when undefined
    const [sql, setSql] = React.useState<string>();
    const [copied, setCopied] = React.useState(false);
    const open = () =>
        request<FeatureCollection<Point>>('addresses.prReportsGeojson', municipalityCode)
            .then((reports) => {
                setCopied(false);
                setSql(prReportsSql(reports, municipalityCode));
            })
            .catch((e: Error) => onError(e.message));
    const copy = () =>
        navigator.clipboard
            .writeText(sql ?? '')
            .then(() => setCopied(true))
            .catch((e: Error) => onError(e.message));
    return (
        <>
            <WaButton
                size="s"
                appearance="outlined"
                title="Requête UPDATE unique du rôle foncier corrigé de la Chaire Mobilité (pas celui du MAMH)"
                onClick={open}
            >
                SQL du rôle foncier Chaire Mobilité
            </WaButton>
            <WaDialog
                className="sql-dialog"
                label="Mise à jour du rôle foncier Chaire Mobilité"
                open={sql !== undefined}
                onWaAfterHide={() => setSql(undefined)}
            >
                <pre className="sql-update">{sql}</pre>
                {copied && <p>Requête copiée.</p>}
                <WaButton slot="footer" size="s" onClick={copy}>
                    Copier
                </WaButton>
                <WaButton
                    slot="footer"
                    size="s"
                    onClick={() =>
                        downloadText(
                            sql ?? '',
                            `role-foncier-chaire-mobilite-mise-a-jour-${municipalityCode}.sql`,
                            'application/sql'
                        )
                    }
                >
                    Télécharger (.sql)
                </WaButton>
                <WaButton
                    slot="footer"
                    size="s"
                    appearance="plain"
                    onClick={() => setSql(undefined)}
                >
                    Fermer
                </WaButton>
            </WaDialog>
        </>
    );
};

export default PrReportsSqlDialog;
