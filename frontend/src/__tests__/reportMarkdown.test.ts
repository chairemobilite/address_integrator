import { describe, expect, test } from 'vitest';

import {
    reportFileName,
    reportMarkdown,
    reportTitle,
    type MunicipalityReport,
} from '../components/reportMarkdown.js';

const REPORT: MunicipalityReport = {
    municipality_code: 1042,
    municipality_name: 'Grosse-Île',
    date: '2026-11-19',
    sections: [
        {
            title: 'Rues',
            tables: [
                { title: 'Rues', columns: ['Rues', 'Nombre'], rows: [['Rues combinées', '25']] },
                { title: 'Rues ignorées', columns: ['Rue', 'Raison'], rows: [] },
            ],
        },
        {
            title: 'Adresses',
            tables: [
                {
                    title: 'Adresses ignorées',
                    columns: ['Adresse', 'Raison'],
                    rows: [['7 Chemin Head', 'Terrain | vague,\n sans bâtiment']],
                },
            ],
        },
    ],
};

describe('municipality report', () => {
    test('reportTitle: name and code of the municipality', () => {
        expect(reportTitle(REPORT)).toBe('Validation des rues et des adresses : Grosse-Île (1042)');
    });

    test('reportFileName: municipality code and date', () => {
        expect(reportFileName(REPORT)).toBe('rapport_1042_2026-11-19');
    });

    test('reportMarkdown: sections, tables, empty table and escaped cells', () => {
        expect(reportMarkdown(REPORT)).toBe(
            [
                '# Validation des rues et des adresses : Grosse-Île (1042)',
                '',
                'Rapport du 2026-11-19',
                '',
                '## Rues',
                '',
                '### Rues',
                '',
                '| Rues | Nombre |',
                '| --- | --- |',
                '| Rues combinées | 25 |',
                '',
                '### Rues ignorées',
                '',
                'Aucune.',
                '',
                '## Adresses',
                '',
                '### Adresses ignorées',
                '',
                '| Adresse | Raison |',
                '| --- | --- |',
                '| 7 Chemin Head | Terrain \\| vague, sans bâtiment |',
                '',
            ].join('\n')
        );
    });
});
