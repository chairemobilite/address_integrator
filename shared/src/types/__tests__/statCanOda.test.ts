import { describe, test, expect } from 'vitest';

import {
    StatCanOdaRecord,
    StatCanOdaCsvRecord,
    DbStatCanOdaRecordGeogAsPoint,
} from '../statCanOda.js';

describe('StatCanOda Types', () => {
    // Test the type definitions by creating valid objects
    test('StatCanOdaRecord can be created with valid data', () => {
        const record: StatCanOdaRecord = {
            id: 123,
            originalId: 'test-original-id',
            groupId: 1,
            sourceId: 2,
            providerId: 3,
            provider: 'Test Provider',
            csdId: 4,
            csdName: 'Test CSD',
            unitNumberWithSuffix: '101',
            civicNumberWithSuffix: '123A',
            fullStreetName: 'Main Street',
            streetName: 'Main',
            streetType: 'Street',
            streetDirection: 'N',
            fullAddress: '123A Main Street N',
            city: 'Test City',
            cityImputed: 'Test City Imputed',
            streetNameImputed: 'Main Imputed',
            streetTypeImputed: 'Street Imputed',
            streetDirectionImputed: 'N Imputed',
            postalCode: 'A1B 2C3',
            geog: {
                type: 'Point',
                coordinates: [-123.456, 45.678],
            },
            createdAt: new Date('2023-01-01'),
            updatedAt: new Date('2023-01-02'),
        };

        expect(record).toBeDefined();
        expect(record.id).toBe(123);
        expect(record.originalId).toBe('test-original-id');
        expect(record.geog?.coordinates).toEqual([-123.456, 45.678]);
    });

    test('StatCanOdaRecord can be created with optional id', () => {
        const record: StatCanOdaRecord = {
            id: undefined,
            originalId: 'test-original-id',
            groupId: 1,
            sourceId: 2,
            providerId: 3,
            provider: 'Test Provider',
            csdId: 4,
            csdName: 'Test CSD',
            unitNumberWithSuffix: '101',
            civicNumberWithSuffix: '123A',
            fullStreetName: 'Main Street',
            streetName: 'Main',
            streetType: 'Street',
            streetDirection: 'N',
            fullAddress: '123A Main Street N',
            city: 'Test City',
            cityImputed: 'Test City Imputed',
            streetNameImputed: 'Main Imputed',
            streetTypeImputed: 'Street Imputed',
            streetDirectionImputed: 'N Imputed',
            postalCode: 'A1B 2C3',
            geog: {
                type: 'Point',
                coordinates: [-123.456, 45.678],
            },
            createdAt: new Date('2023-01-01'),
            updatedAt: new Date('2023-01-02'),
        };

        expect(record).toBeDefined();
        expect(record.id).toBeUndefined();
        expect(record.originalId).toBe('test-original-id');
        expect(record.geog?.coordinates).toEqual([-123.456, 45.678]);
    });

    test('StatCanOdaCsvRecord can be created with valid data', () => {
        const csvRecord: StatCanOdaCsvRecord = {
            id: 'test-original-id',
            group_id: 1,
            source_id: 2,
            pruid: 3,
            provider: 'Test Provider',
            csduid: 4,
            csdname: 'Test CSD',
            unit: '101',
            street_no: '123A',
            street: 'Main Street',
            str_name: 'Main',
            str_type: 'Street',
            str_dir: 'N',
            full_addr: '123A Main Street N',
            city: 'Test City',
            city_pcs: 'Test City Imputed',
            str_name_pcs: 'Main Imputed',
            str_type_pcs: 'Street Imputed',
            str_dir_pcs: 'N Imputed',
            postal_code: 'A1B 2C3',
            latitude: 45.678,
            longitude: -123.456,
        };

        expect(csvRecord).toBeDefined();
        expect(csvRecord.id).toBe('test-original-id');
        expect(csvRecord.latitude).toBe(45.678);
        expect(csvRecord.longitude).toBe(-123.456);
    });

    test('DbStatCanOdaRecordGeogAsPoint can be created with valid data', () => {
        const dbRecord: DbStatCanOdaRecordGeogAsPoint = {
            id: 123,
            original_id: 'test-original-id',
            group_id: 1,
            source_id: 2,
            provider_id: 3,
            provider: 'Test Provider',
            csd_id: 4,
            csd_name: 'Test CSD',
            unit_number_with_suffix: '101',
            civic_number_with_suffix: '123A',
            full_street_name: 'Main Street',
            street_name: 'Main',
            street_type: 'Street',
            street_direction: 'N',
            full_address: '123A Main Street N',
            city: 'Test City',
            city_imputed: 'Test City Imputed',
            street_name_imputed: 'Main Imputed',
            street_type_imputed: 'Street Imputed',
            street_direction_imputed: 'N Imputed',
            postal_code: 'A1B 2C3',
            geog: {
                type: 'Point',
                coordinates: [-123.456, 45.678],
            },
            created_at: new Date('2023-01-01'),
            updated_at: new Date('2023-01-02'),
        };

        expect(dbRecord).toBeDefined();
        expect(dbRecord.id).toBe(123);
        expect(dbRecord.original_id).toBe('test-original-id');
        expect(dbRecord.geog?.coordinates).toEqual([-123.456, 45.678]);
    });
});
