import { describe, test, expect, vi, beforeEach } from 'vitest';
import fs from 'fs';
import { db } from '../../db/quebecOdonyms/connection.js';
import { readStreamStep } from '../../utils/lineByLinePapaparse.js';
import { main } from '../importQuebecOdonyms.js';

// Mock fs
vi.mock('fs', () => ({
    default: {
        existsSync: vi.fn(),
    },
}));

// Mock child_process
vi.mock('child_process', () => ({
    execSync: vi.fn(() => Buffer.from('10')),
}));

// At the top level, outside of the mock definition
const insertMock = vi.fn().mockReturnValue({
    onConflict: vi.fn().mockReturnValue({
        merge: vi.fn().mockResolvedValue([]),
    }),
});

// Mock database
vi.mock('../../db/quebecOdonyms/connection.js', () => {
    const rawMock = vi.fn().mockResolvedValue(undefined);

    const mockDb = vi.fn((table) => ({
        insert: insertMock, // Use the top-level insertMock
    })) as unknown as typeof db;

    mockDb.raw = rawMock;
    mockDb.destroy = vi.fn().mockResolvedValue(undefined);

    return { db: mockDb };
});

// Mock line-by-line parser
vi.mock('../../utils/lineByLinePapaparse.js', () => ({
    readStreamStep: vi.fn(),
}));

// Mock cli-progress
vi.mock('cli-progress', () => ({
    default: {
        SingleBar: vi.fn().mockImplementation(() => ({
            start: vi.fn(),
            update: vi.fn(),
            stop: vi.fn(),
        })),
    },
}));

describe('importQuebecOdonyms', () => {
    const mockOfficialData = [
        {
            Identifiant: '123',
            Toponyme: 'Rue Test',
            Type_entite: 'Rue',
            Code_geographique: '12345',
            Municipalite: 'Test City',
            MRC: 'Test MRC',
            Region_administrative: 'Test Region',
            Statut: 'Officiel',
            Origine: 'Test origin description',
            Commentaire: 'Test comment',
            Date_officialisation: '2023-01-01',
            Date_decision: '2023-01-01',
            Date_parution: '2023-01-15',
            No_resolution: 'RES-2023-001',
            Numero_MTQ: 'MTQ-123',
            Latitude: '45.5017',
            Longitude: '-73.5673',
            Feuillet_carto: '31H12-202',
        },
        {
            Identifiant: '456',
            Toponyme: 'Boulevard Example',
            Type_entite: 'Boulevard',
            Code_geographique: '67890',
            Municipalite: 'Example City',
            MRC: 'Example MRC',
            Region_administrative: 'Example Region',
            Statut: 'Officiel',
            Origine: 'Example origin description',
            Commentaire: 'Example comment',
            Date_officialisation: '2023-02-01',
            Date_decision: '2023-02-01',
            Date_parution: '2023-02-15',
            No_resolution: 'RES-2023-002',
            Numero_MTQ: 'MTQ-456',
            Latitude: '46.8139',
            Longitude: '-71.2080',
            Feuillet_carto: '21L14-201',
        },
    ];

    const mockDesofficializedData = [
        {
            Identifiant: '789',
            Ancien_nom_officiel: 'Old Street Name',
            Type_entite: 'Rue',
            Code_geographique: '12345',
            Municipalite: 'Test City',
            MRC: 'Test MRC',
            Region_administrative: 'Test Region',
            Statut: 'Désofficialisation',
            Origine: 'Test origin description',
            Commentaire: 'Test comment',
            Date_officialisation: '2020-01-01',
            Date_decision: '2023-03-01',
            Date_desofficialisation: '2023-03-01',
            No_resolution: 'RES-2023-003',
            Numero_MTQ: 'MTQ-789',
            Latitude: '45.5017',
            Longitude: '-73.5673',
            Feuillet_carto: '31H12-202',
        },
        {
            Identifiant: '012',
            Ancien_nom_officiel: 'Former Avenue',
            Type_entite: 'Avenue',
            Code_geographique: '67890',
            Municipalite: 'Example City',
            MRC: 'Example MRC',
            Region_administrative: 'Example Region',
            Statut: 'Désofficialisation',
            Origine: 'Example origin description',
            Commentaire: 'Example comment',
            Date_officialisation: '2019-01-01',
            Date_decision: '2023-04-01',
            Date_desofficialisation: '2023-04-01',
            No_resolution: 'RES-2023-004',
            Numero_MTQ: 'MTQ-012',
            Latitude: '46.8139',
            Longitude: '-71.2080',
            Feuillet_carto: '21L14-201',
        },
    ];

    beforeEach(() => {
        vi.clearAllMocks();

        // Reset db mock to its original implementation
        const insertMock = vi.fn().mockReturnValue({
            onConflict: vi.fn().mockReturnValue({
                merge: vi.fn().mockResolvedValue([]),
            }),
        });

        /* eslint-disable @typescript-eslint/no-unused-vars */
        vi.mocked(db).mockImplementation((table) => {
            return {
                insert: insertMock,
            } as unknown as ReturnType<typeof db>;
        });

        // Mock file existence check
        vi.mocked(fs.existsSync).mockReturnValue(true);

        // Mock line-by-line parser to return our test data
        vi.mocked(readStreamStep).mockImplementation(async (filePath, callback) => {
            const data = filePath.includes('official') ? mockOfficialData : mockDesofficializedData;
            for (let i = 0; i < data.length; i++) {
                await callback(i, data[i]);
            }
        });
    });

    test('successfully imports both CSV files', async () => {
        await main({
            officialFile: 'official.csv',
            desofficializedFile: 'desofficialized.csv',
            batchSize: '2',
            officialTable: 'official_table',
            desofficializedTable: 'desofficialized_table',
            dryRun: false,
            truncate: false,
        });

        // Verify file existence was checked for both files
        expect(fs.existsSync).toHaveBeenCalledWith('official.csv');
        expect(fs.existsSync).toHaveBeenCalledWith('desofficialized.csv');

        // Verify database operations for both tables
        expect(db).toHaveBeenCalledWith('official_table');
        expect(db).toHaveBeenCalledWith('desofficialized_table');
    });

    test('handles official file not found error', async () => {
        // Mock official file not existing
        vi.mocked(fs.existsSync).mockImplementationOnce(() => false);

        await expect(
            main({
                officialFile: 'nonexistent.csv',
                desofficializedFile: 'desofficialized.csv',
                batchSize: '2',
                officialTable: 'official_g',
                desofficializedTable: 'desofficialized_table',
                dryRun: false,
                truncate: false,
            })
        ).rejects.toThrow('Official odonyms file not found: nonexistent.csv');

        expect(fs.existsSync).toHaveBeenCalledWith('nonexistent.csv');
        expect(db).not.toHaveBeenCalled();
    });

    test('handles desofficialized file not found error', async () => {
        // Mock desofficialized file not existing
        vi.mocked(fs.existsSync)
            .mockImplementationOnce(() => true)
            .mockImplementationOnce(() => false);

        await expect(
            main({
                officialFile: 'official.csv',
                desofficializedFile: 'nonexistent.csv',
                batchSize: '2',
                officialTable: 'official_g',
                desofficializedTable: 'desofficialized_table',
                dryRun: false,
                truncate: false,
            })
        ).rejects.toThrow('Desofficialized odonyms file not found: nonexistent.csv');

        expect(fs.existsSync).toHaveBeenCalledWith('nonexistent.csv');
    });

    test('handles dry run mode', async () => {
        await main({
            officialFile: 'official.csv',
            desofficializedFile: 'desofficialized.csv',
            batchSize: '2',
            officialTable: 'official_table',
            desofficializedTable: 'desofficialized_table',
            dryRun: true,
            truncate: false,
        });

        // Verify no database insertions occurred
        expect(db).not.toHaveBeenCalled();
    });

    test('handles database errors', async () => {
        // Mock database error - use mockImplementationOnce
        vi.mocked(db).mockImplementationOnce(() => {
            throw new Error('Database error');
        });

        await expect(
            main({
                officialFile: 'official.csv',
                desofficializedFile: 'desofficialized.csv',
                batchSize: '2',
                officialTable: 'official_table',
                desofficializedTable: 'desofficialized_table',
                dryRun: false,
                truncate: false,
            })
        ).rejects.toThrow('Database error');
    });

    test('handles truncate mode', async () => {
        await main({
            officialFile: 'official.csv',
            desofficializedFile: 'desofficialized.csv',
            batchSize: '2',
            officialTable: 'official_table',
            desofficializedTable: 'desofficialized_table',
            dryRun: false,
            truncate: true,
        });

        // Verify truncate was called with correct raw SQL for both tables
        const rawMock = vi.mocked(db.raw);
        expect(rawMock).toHaveBeenCalledWith(
            'TRUNCATE TABLE desofficialized_table, official_table CASCADE'
        );
    });

    test('handles truncate error', async () => {
        // Mock raw to throw an error
        const truncateError = new Error('Truncate failed');
        vi.mocked(db.raw).mockRejectedValueOnce(truncateError);

        await expect(
            main({
                officialFile: 'official.csv',
                desofficializedFile: 'desofficialized.csv',
                batchSize: '2',
                officialTable: 'official_table',
                desofficializedTable: 'desofficialized_table',
                dryRun: false,
                truncate: true,
            })
        ).rejects.toThrow('Truncate failed');

        // Verify that insert was not called after truncate failed
        expect(insertMock).not.toHaveBeenCalled();
    });

    test('skips truncate when truncate option is false', async () => {
        await main({
            officialFile: 'official.csv',
            desofficializedFile: 'desofficialized.csv',
            batchSize: '2',
            officialTable: 'official_table',
            desofficializedTable: 'desofficialized_table',
            dryRun: false,
            truncate: false,
        });

        // Get the mock functions for both tables
        const officialTableMock = vi.mocked(db).mock.results[0].value;
        const desofficializedTableMock = vi.mocked(db).mock.results[1].value;

        const rawMock = vi.mocked(db.raw);
        // Verify truncate was not called for either table
        expect(rawMock).not.toHaveBeenCalled();

        // Verify only insert operations occurred
        const calls = vi.mocked(db).mock.calls;
        expect(calls.length).toBe(2); // One call for each table's insert
        expect(calls[0]).toEqual(['official_table']);
        expect(calls[1]).toEqual(['desofficialized_table']);
    });

    test('does not truncate in dry run mode', async () => {
        await main({
            officialFile: 'official.csv',
            desofficializedFile: 'desofficialized.csv',
            batchSize: '2',
            officialTable: 'official_table',
            desofficializedTable: 'desofficialized_table',
            dryRun: true,
            truncate: true,
        });

        // Verify db was not called at all in dry run mode
        expect(db).not.toHaveBeenCalled();
    });
});
