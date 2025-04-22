import { describe, test, expect } from 'vitest';
import path from 'path';
import { readStreamStep } from '../lineByLinePapaparse.js';

describe('lineByLinePapaparse', () => {
    const testDataDir = path.join(process.cwd(), 'src/utils/__tests__/test-data');

    test('processes CSV data correctly', async () => {
        const processed: any[] = [];
        await readStreamStep(path.join(testDataDir, 'basic.csv'), async (i, obj) => {
            processed.push(obj);
        });

        expect(processed).toHaveLength(2);
        expect(processed[0]).toEqual({
            name: 'John',
            age: 30,
            city: 'New York',
        });
        expect(processed[1]).toEqual({
            name: 'Alice',
            age: 25,
            city: 'Paris',
        });
    });

    test('handles empty file correctly', async () => {
        const processed: any[] = [];
        await readStreamStep(path.join(testDataDir, 'empty.csv'), async (i, obj) => {
            processed.push(obj);
        });

        expect(processed).toHaveLength(0);
    });

    test('handles file not found error', async () => {
        await expect(
            readStreamStep(path.join(testDataDir, 'nonexistent.csv'), async () => {
                // noop
            })
        ).rejects.toThrow();
    });

    test('handles UTF-8 characters correctly', async () => {
        const processed: any[] = [];
        await readStreamStep(path.join(testDataDir, 'utf8.csv'), async (i, obj) => {
            processed.push(obj);
        });

        expect(processed).toHaveLength(2);
        expect(processed[0]).toEqual({
            name: 'José',
            city: 'Montréal',
        });
        expect(processed[1]).toEqual({
            name: 'André',
            city: 'Québec',
        });
    });

    test('processes data with quoted fields correctly', async () => {
        const processed: any[] = [];
        await readStreamStep(path.join(testDataDir, 'quoted.csv'), async (i, obj) => {
            processed.push(obj);
        });

        expect(processed).toHaveLength(2);
        expect(processed[0]).toEqual({
            name: 'Smith, John',
            description: 'Description with, comma',
        });
        expect(processed[1]).toEqual({
            name: 'Doe, Jane',
            description: 'Another, complex, description',
        });
    });
});
