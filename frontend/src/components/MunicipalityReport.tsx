import React from 'react';
import { useTranslation } from 'react-i18next';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';

import { request } from '../socket.js';
import { downloadText } from './downloadGeojson.js';
import {
    reportFileName,
    reportMarkdown,
    reportTitle,
    type MunicipalityReport as Report,
    type ReportTable,
} from './reportMarkdown.js';

type Props = {
    municipalityCode: number;
    municipalityName: string;
    onClose: () => void;
    onError: (message: string) => void;
};

/**
 * Number of a count cell, to align the counts of a table to the right, with the header of a column holding only
 * counts
 */
const COUNT = /^\d+$/;

/**
 * Table of a report, with its title and number of rows; a table without rows says so instead
 * @param props.table Table of the report
 */
const Table = ({ table }: { table: ReportTable }): React.JSX.Element => (
    <section className="report-table">
        <h3>{table.title}</h3>
        {table.rows.length === 0 ? (
            <p>Aucune.</p>
        ) : (
            <table>
                <thead>
                    <tr>
                        {table.columns.map((column, index) => (
                            <th
                                key={column}
                                className={
                                    table.rows.every((row) => COUNT.test(row[index]))
                                        ? 'report-count'
                                        : undefined
                                }
                            >
                                {column}
                            </th>
                        ))}
                    </tr>
                </thead>
                <tbody>
                    {table.rows.map((row, index) => (
                        // The rows of a table are not reordered
                        <tr key={index}>
                            {row.map((cell, column) => (
                                <td
                                    key={table.columns[column]}
                                    className={COUNT.test(cell) ? 'report-count' : undefined}
                                >
                                    {cell}
                                </td>
                            ))}
                        </tr>
                    ))}
                </tbody>
            </table>
        )}
    </section>
);

/**
 * Report of the validation of the streets and addresses of a municipality (`reports.municipality` of the
 * api-server), shown in place of the map: its counts and lists, in French whatever the language of the interface, with buttons to export it in Markdown, to print it
 * (the print dialog of the browser saves it as a PDF, the rest of the page being hidden when printing) and to
 * close it.
 * @param props.municipalityCode Municipality of the report
 * @param props.municipalityName Its name, shown while the report loads
 * @param props.onClose Called to close the report
 * @param props.onError Called with the error message of a failed request
 */
const MunicipalityReport = ({
    municipalityCode,
    municipalityName,
    onClose,
    onError,
}: Props): React.JSX.Element => {
    const { t } = useTranslation();
    const [report, setReport] = React.useState<Report>();
    React.useEffect(() => {
        setReport(undefined);
        request<Report>('reports.municipality', municipalityCode)
            .then(setReport)
            .catch((e: Error) => onError(e.message));
    }, [municipalityCode, onError]);
    return (
        <article className="municipality-report">
            <header className="report-actions">
                <WaButton
                    size="s"
                    appearance="outlined"
                    disabled={!report}
                    onClick={() =>
                        report &&
                        downloadText(
                            reportMarkdown(report),
                            `${reportFileName(report)}.md`,
                            'text/markdown'
                        )
                    }
                >
                    {t('municipalityReport.markdown')}
                </WaButton>
                <WaButton
                    size="s"
                    appearance="outlined"
                    disabled={!report}
                    title={t('municipalityReport.pdfTitle')}
                    onClick={() => window.print()}
                >
                    {t('municipalityReport.pdf')}
                </WaButton>
                <WaButton size="s" onClick={onClose}>
                    {t('common.close')}
                </WaButton>
            </header>
            {report ? (
                <>
                    <h1>{reportTitle(report)}</h1>
                    <p>Rapport du {report.date}</p>
                    {report.sections.map((section) => (
                        <section key={section.title}>
                            <h2>{section.title}</h2>
                            {section.tables.map((table) => (
                                <Table key={table.title} table={table} />
                            ))}
                        </section>
                    ))}
                </>
            ) : (
                <p>{t('municipalityReport.preparing', { municipality: municipalityName })}</p>
            )}
        </article>
    );
};

export default MunicipalityReport;
