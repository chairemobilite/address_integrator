import { describe, test, expect, vi, beforeEach } from 'vitest';
import fs from 'fs';
import { db } from '../../db/statCanOda/connection.js';
import { readStreamStep } from '../../utils/lineByLinePapaparse.js';
import { main, ImportStatCanOdaOptions } from '../importStatCanOda.js';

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

// Mock database
vi.mock('../../db/statCanOda/connection.js', () => {
    const truncateMock = vi.fn().mockResolvedValue(undefined);
    const insertMock = vi.fn().mockReturnValue({
        onConflict: vi.fn().mockReturnValue({
            merge: vi.fn().mockResolvedValue([]),
        }),
    });

    /* eslint-disable @typescript-eslint/no-unused-vars */
    const mockDb = vi.fn((table) => ({
        insert: insertMock,
        truncate: truncateMock,
    })) as unknown as typeof db;

    // Add methods that should be available on the main db object
    mockDb.destroy = vi.fn().mockResolvedValue(undefined);

    return { db: mockDb };
});

// Mock line-by-line parser
vi.mock('../../utils/lineByLinePapaparse.js', () => ({
    readStreamStep: vi.fn(),
}));

// Mock wkx
vi.mock('wkx', () => ({
    Geometry: {
        parseGeoJSON: vi.fn(() => ({
            toWkb: () => ({
                toString: () => '0101000020E6100000A4703D0AD7A35EC0C3F5285C8FC24640',
            }),
        })),
    },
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

describe('importStatCanOda', () => {
    const mockCsvData = [
        {
            id: '123',
            group_id: '1',
            source_id: '2',
            pruid: '3',
            provider: 'Test Provider',
            latitude: '45.678',
            longitude: '-123.456',
            postal_code: 'A1B 2C3',
        },
        {
            id: '456',
            group_id: '4',
            source_id: '5',
            pruid: '6',
            provider: 'Another Provider',
            latitude: '45.679',
            longitude: '-123.457',
            postal_code: 'X1Y 2Z3',
        },
    ];

    beforeEach(() => {
        vi.clearAllMocks();

        // Reset db mock to its original implementation
        const truncateMock = vi.fn().mockResolvedValue(undefined);
        const insertMock = vi.fn().mockReturnValue({
            onConflict: vi.fn().mockReturnValue({
                merge: vi.fn().mockResolvedValue([]),
            }),
        });

        /* eslint-disable @typescript-eslint/no-unused-vars */
        vi.mocked(db).mockImplementation((table) => {
            return {
                insert: insertMock,
                truncate: truncateMock,
            } as unknown as ReturnType<typeof db>;
        });

        // Mock file existence check
        vi.mocked(fs.existsSync).mockReturnValue(true);

        // Mock line-by-line parser to return our test data
        vi.mocked(readStreamStep).mockImplementation(async (_, callback) => {
            for (let i = 0; i < mockCsvData.length; i++) {
                await callback(i, mockCsvData[i]);
            }
        });
    });

    test('successfully imports CSV data', async () => {
        // Import and run the script
        await main({
            file: 'test.csv',
            batchSize: '2',
            table: 'test_table',
            dryRun: false,
        } as ImportStatCanOdaOptions);
        // Verify file existence was checked
        expect(fs.existsSync).toHaveBeenCalledWith('test.csv');
        // Verify database operations
        expect(db).toHaveBeenCalledWith('test_table');
    });

    test('handles file not found error', async () => {
        // Mock file not existing
        vi.mocked(fs.existsSync).mockReturnValue(false);

        // Import and run the script
        await expect(
            main({
                file: 'nonexistent.csv',
                batchSize: '2',
                table: 'test_table',
                dryRun: false,
                truncate: false,
            })
        ).rejects.toThrow('File not found: nonexistent.csv');

        // Verify error handling
        expect(fs.existsSync).toHaveBeenCalledWith('nonexistent.csv');
        expect(db).not.toHaveBeenCalled();
    });

    test('handles dry run mode', async () => {
        // Import and run the script
        await main({
            file: 'test.csv',
            batchSize: '2',
            table: 'test_table',
            dryRun: true,
            truncate: false,
        });

        // Verify no database insertions occurred
        expect(db).not.toHaveBeenCalled();
    });

    test('handles database errors', async () => {
        // Mock database error - use mockImplementationOnce instead of mockImplementation
        vi.mocked(db).mockImplementationOnce(() => {
            throw new Error('Database error');
        });

        await expect(
            main({
                file: 'test.csv',
                batchSize: '2',
                table: 'test_table',
                dryRun: false,
                truncate: false,
            })
        ).rejects.toThrow('Database error');
    });

    test('handles truncate mode', async () => {
        await main({
            file: 'test.csv',
            batchSize: '2',
            table: 'test_table',
            dryRun: false,
            truncate: true,
        });

        // Get the mock functions for the table
        const tableMock = vi.mocked(db).mock.results[0].value;

        // Verify truncate was called
        expect(tableMock.truncate).toHaveBeenCalled();

        // Verify the order of operations
        const calls = vi.mocked(db).mock.calls;
        expect(calls[0]).toEqual(['test_table']); // First call for truncate
        expect(calls[1]).toEqual(['test_table']); // Second call for insert
    });

    test('does not truncate in dry run mode', async () => {
        await main({
            file: 'test.csv',
            batchSize: '2',
            table: 'test_table',
            dryRun: true,
            truncate: true,
        });

        // Verify db was not called at all in dry run mode
        expect(db).not.toHaveBeenCalled();
    });

    test('skips truncate when truncate option is false', async () => {
        await main({
            file: 'test.csv',
            batchSize: '2',
            table: 'test_table',
            dryRun: false,
            truncate: false,
        });

        // Get the mock functions for the table
        const tableMock = vi.mocked(db).mock.results[0].value;

        // Verify truncate was not called
        expect(tableMock.truncate).not.toHaveBeenCalled();
    });

    test('handles truncate error', async () => {
        // Mock truncate to throw an error
        const truncateError = new Error('Truncate failed');
        const truncateMock = vi.fn().mockRejectedValue(truncateError);
        const insertMock = vi.fn().mockReturnValue({
            onConflict: vi.fn().mockReturnValue({
                merge: vi.fn().mockResolvedValue([]),
            }),
        });

        /* eslint-disable @typescript-eslint/no-unused-vars */
        vi.mocked(db).mockImplementationOnce((table) => {
            return {
                insert: insertMock,
                truncate: truncateMock,
            } as unknown as ReturnType<typeof db>;
        });

        await expect(
            main({
                file: 'test.csv',
                batchSize: '2',
                table: 'test_table',
                dryRun: false,
                truncate: true,
            })
        ).rejects.toThrow('Truncate failed');

        // Verify that insert was not called after truncate failed
        expect(insertMock).not.toHaveBeenCalled();
    });
});
