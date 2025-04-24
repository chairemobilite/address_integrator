import { describe, test, expect, vi, beforeEach } from 'vitest';
import * as wkx from 'wkx';
import { point as turfPoint } from '@turf/turf';
import { fromDbAsPoint, toDbAsPoint, toDbAsText, csvToDbAsText } from '../statCanOdaMapper.js';
import {
    StatCanOdaRecord,
    StatCanOdaCsvRecord,
    DbStatCanOdaRecordGeogAsPoint,
    DbStatCanOdaRecordGeogAsText,
} from 'shared/src/types/statCanOda.js';

// Mock wkx
vi.mock('wkx', () => {
    const mockToWkb = vi.fn().mockReturnValue({
        toString: vi.fn().mockReturnValue('0101000020E6100000A4703D0AD7A35EC0C3F5285C8FC24640'), // point
    });
    const mockParseGeoJSON = vi.fn().mockReturnValue({ toWkb: mockToWkb });
    return {
        Geometry: {
            parseGeoJSON: mockParseGeoJSON,
        },
    };
});

// Mock @turf/turf
vi.mock('@turf/turf', () => ({
    point: vi.fn().mockReturnValue({
        geometry: {
            type: 'Point',
            coordinates: [-123.456, 45.678],
        },
    }),
}));

describe('statCanOdaMapper', () => {
    beforeEach(() => {
        vi.clearAllMocks();
    });

    // Sample data for tests
    const samplePoint: GeoJSON.Point = {
        type: 'Point',
        coordinates: [-123.456, 45.678],
    };

    const testRecord: StatCanOdaRecord = {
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
        geog: samplePoint,
        createdAt: new Date('2023-01-01'),
        updatedAt: new Date('2023-01-02'),
    };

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
        geog: samplePoint,
        created_at: new Date('2023-01-01'),
        updated_at: new Date('2023-01-02'),
    };

    const csvRecord: StatCanOdaCsvRecord = {
        id: '123',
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

    test('toDbAsPoint converts camelCase to snake_case', () => {
        const result = toDbAsPoint(testRecord);

        expect(result.id).toBe(testRecord.id);
        expect(result.group_id).toBe(testRecord.groupId);
        expect(result.source_id).toBe(testRecord.sourceId);
        expect(result.provider_id).toBe(testRecord.providerId);
        expect(result.provider).toBe(testRecord.provider);
        expect(result.csd_id).toBe(testRecord.csdId);
        expect(result.csd_name).toBe(testRecord.csdName);
        expect(result.unit_number_with_suffix).toBe(testRecord.unitNumberWithSuffix);
        expect(result.civic_number_with_suffix).toBe(testRecord.civicNumberWithSuffix);
        expect(result.full_street_name).toBe(testRecord.fullStreetName);
        expect(result.street_name).toBe(testRecord.streetName);
        expect(result.street_type).toBe(testRecord.streetType);
        expect(result.street_direction).toBe(testRecord.streetDirection);
        expect(result.full_address).toBe(testRecord.fullAddress);
        expect(result.city).toBe(testRecord.city);
        expect(result.city_imputed).toBe(testRecord.cityImputed);
        expect(result.street_name_imputed).toBe(testRecord.streetNameImputed);
        expect(result.street_type_imputed).toBe(testRecord.streetTypeImputed);
        expect(result.street_direction_imputed).toBe(testRecord.streetDirectionImputed);
        expect(result.postal_code).toBe(testRecord.postalCode);
        expect(result.geog).toEqual(testRecord.geog);
        expect(result.created_at).toEqual(testRecord.createdAt);
        expect(result.updated_at).toEqual(testRecord.updatedAt);
    });

    test('fromDbAsPoint converts snake_case to camelCase', () => {
        const result = fromDbAsPoint(dbRecord);

        expect(result.id).toBe(dbRecord.id);
        expect(result.groupId).toBe(dbRecord.group_id);
        expect(result.sourceId).toBe(dbRecord.source_id);
        expect(result.providerId).toBe(dbRecord.provider_id);
        expect(result.provider).toBe(dbRecord.provider);
        expect(result.csdId).toBe(dbRecord.csd_id);
        expect(result.csdName).toBe(dbRecord.csd_name);
        expect(result.unitNumberWithSuffix).toBe(dbRecord.unit_number_with_suffix);
        expect(result.civicNumberWithSuffix).toBe(dbRecord.civic_number_with_suffix);
        expect(result.fullStreetName).toBe(dbRecord.full_street_name);
        expect(result.streetName).toBe(dbRecord.street_name);
        expect(result.streetType).toBe(dbRecord.street_type);
        expect(result.streetDirection).toBe(dbRecord.street_direction);
        expect(result.fullAddress).toBe(dbRecord.full_address);
        expect(result.city).toBe(dbRecord.city);
        expect(result.cityImputed).toBe(dbRecord.city_imputed);
        expect(result.streetNameImputed).toBe(dbRecord.street_name_imputed);
        expect(result.streetTypeImputed).toBe(dbRecord.street_type_imputed);
        expect(result.streetDirectionImputed).toBe(dbRecord.street_direction_imputed);
        expect(result.postalCode).toBe(dbRecord.postal_code);
        expect(result.geog).toEqual(dbRecord.geog);
        expect(result.createdAt).toEqual(dbRecord.created_at);
        expect(result.updatedAt).toEqual(dbRecord.updated_at);
    });

    test('toDbAsText converts geog to WKB hex', () => {
        const result = toDbAsText(testRecord);

        expect(result.id).toBe(testRecord.id);
        expect(wkx.Geometry.parseGeoJSON).toHaveBeenCalledWith(testRecord.geog);
        expect(result.geog).toBe('0101000020E6100000A4703D0AD7A35EC0C3F5285C8FC24640');
    });

    test('toDbAsText handles undefined geog', () => {
        const recordWithoutGeog = { ...testRecord, geog: undefined };
        const result = toDbAsText(recordWithoutGeog);

        expect(result.geog).toBeUndefined();
        expect(wkx.Geometry.parseGeoJSON).not.toHaveBeenCalled();
    });

    test('csvToDbAsText converts CSV record to DB record with WKB geog', () => {
        const result = csvToDbAsText(csvRecord) as DbStatCanOdaRecordGeogAsText;

        expect(result.id).toBe(undefined);
        expect(result.original_id).toBe(csvRecord.id);
        expect(result.group_id).toBe(csvRecord.group_id);
        expect(result.source_id).toBe(csvRecord.source_id);
        expect(result.provider_id).toBe(csvRecord.pruid);
        expect(result.provider).toBe(csvRecord.provider);
        expect(result.csd_id).toBe(csvRecord.csduid);
        expect(result.csd_name).toBe(csvRecord.csdname);
        expect(result.unit_number_with_suffix).toBe(csvRecord.unit);
        expect(result.civic_number_with_suffix).toBe(csvRecord.street_no);
        expect(result.full_street_name).toBe(csvRecord.street);
        expect(result.street_name).toBe(csvRecord.str_name);
        expect(result.street_type).toBe(csvRecord.str_type);
        expect(result.street_direction).toBe(csvRecord.str_dir);
        expect(result.full_address).toBe(csvRecord.full_addr);
        expect(result.city).toBe(csvRecord.city);
        expect(result.city_imputed).toBe(csvRecord.city_pcs);
        expect(result.street_name_imputed).toBe(csvRecord.str_name_pcs);
        expect(result.street_type_imputed).toBe(csvRecord.str_type_pcs);
        expect(result.street_direction_imputed).toBe(csvRecord.str_dir_pcs);
        expect(result.postal_code).toBe(csvRecord.postal_code);

        expect(turfPoint).toHaveBeenCalledWith([csvRecord.longitude, csvRecord.latitude]);
        expect(wkx.Geometry.parseGeoJSON).toHaveBeenCalled();
        expect(result.geog).toBe('0101000020E6100000A4703D0AD7A35EC0C3F5285C8FC24640');
    });

    test('csvToDbAsText handles missing coordinates', () => {
        const csvRecordWithoutCoordinates: StatCanOdaCsvRecord = {
            id: '123',
            postal_code: 'A1B 2C3',
        };

        const result = csvToDbAsText(csvRecordWithoutCoordinates);

        expect(result.id).toBe(undefined);
        expect(result.original_id).toBe(csvRecordWithoutCoordinates.id);
        expect(result.postal_code).toBe(csvRecordWithoutCoordinates.postal_code);
        expect(result.geog).toBeUndefined();
        expect(turfPoint).not.toHaveBeenCalled();
        expect(wkx.Geometry.parseGeoJSON).not.toHaveBeenCalled();
    });

    test('Round trip conversion preserves data', () => {
        const dbConverted = toDbAsPoint(testRecord);
        const recordRoundTrip = fromDbAsPoint(dbConverted);

        // Check key properties to ensure data is preserved
        expect(recordRoundTrip.id).toBe(testRecord.id);
        expect(recordRoundTrip.groupId).toBe(testRecord.groupId);
        expect(recordRoundTrip.provider).toBe(testRecord.provider);
        expect(recordRoundTrip.fullAddress).toBe(testRecord.fullAddress);
        expect(recordRoundTrip.postalCode).toBe(testRecord.postalCode);
        expect(recordRoundTrip.geog).toEqual(testRecord.geog);
        expect(recordRoundTrip.createdAt).toEqual(testRecord.createdAt);
        expect(recordRoundTrip.updatedAt).toEqual(testRecord.updatedAt);
    });

    // Test handling of optional fields
    test('Mappers handle optional fields correctly', () => {
        const minimalRecord: StatCanOdaRecord = {
            originalId: 'test-original-id',
        };

        const dbResult = toDbAsPoint(minimalRecord);
        expect(dbResult.id).toBeUndefined();
        expect(dbResult.group_id).toBeUndefined();
        expect(dbResult.geog).toBeUndefined();

        const recordResult = fromDbAsPoint(dbResult);
        expect(recordResult.id).toBeUndefined();
        expect(recordResult.groupId).toBeUndefined();
        expect(recordResult.geog).toBeUndefined();
    });
});
