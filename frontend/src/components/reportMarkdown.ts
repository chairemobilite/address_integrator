/** `ReportTable` (rust/backend/src/db/combined/municipality_report/mod.rs): counts or a list */
export type ReportTable = {
    title: string;
    columns: string[];
    /** One cell per column */
    rows: string[][];
};

/** `ReportSection` of the api-server: a part of a report, e.g. the streets */
export type ReportSection = {
    title: string;
    tables: ReportTable[];
};

/** `MunicipalityReport` of the api-server (`reports.municipality`): validation of the streets and addresses */
export type MunicipalityReport = {
    municipality_code: number;
    municipality_name: string;
    /** Local date of the report, `YYYY-MM-DD` */
    date: string;
    sections: ReportSection[];
};

/**
 * Title of the report of a municipality
 * @param report Report of the municipality
 * @returns The title, with the name and code of the municipality
 */
export const reportTitle = (report: MunicipalityReport): string =>
    `Validation des rues et des adresses : ${report.municipality_name} (${report.municipality_code})`;

/**
 * Name of the file of an exported report, without extension
 * @param report Report of the municipality
 * @returns The name, with the municipality code and the date of the report
 */
export const reportFileName = (report: MunicipalityReport): string =>
    `rapport_${report.municipality_code}_${report.date}`;

/**
 * Cell of a Markdown table: on one line, its pipes escaped
 * @param text Text of the cell
 * @returns The cell
 */
const markdownCell = (text: string): string => text.replace(/\|/g, '\\|').replace(/\s*\n\s*/g, ' ');

/**
 * Table of a report in Markdown, with its title; a table without rows says so instead
 * @param table Table of the report
 * @returns The Markdown lines
 */
const tableMarkdown = ({ title, columns, rows }: ReportTable): string[] => [
    `### ${title}`,
    '',
    ...(rows.length === 0
        ? ['Aucune.']
        : [columns, columns.map(() => '---'), ...rows].map(
              (cells) => `| ${cells.map(markdownCell).join(' | ')} |`
          )),
    '',
];

/**
 * Report of a municipality in Markdown: its title and date, then the tables of each section
 * @param report Report of the municipality
 * @returns The Markdown text
 */
export const reportMarkdown = (report: MunicipalityReport): string =>
    [
        `# ${reportTitle(report)}`,
        '',
        `Rapport du ${report.date}`,
        '',
        ...report.sections.flatMap((section) => [
            `## ${section.title}`,
            '',
            ...section.tables.flatMap(tableMarkdown),
        ]),
    ].join('\n');
