import { describe, test, expect } from 'vitest';

import {
    PropertyRegistryRecord,
    DbPropertyRegistryRecord,
    DbPropertyRegistryRecordGeogAsPoint,
    DbPropertyRegistryRecordGeogAsText,
} from '../propertyRegistry.js';

// Sample GeoJSON objects for testing
const samplePoint: GeoJSON.Point = {
    type: 'Point',
    coordinates: [-73.567, 45.501],
};

describe('PropertyRegistry Types', () => {
    // Test the main record type
    test('PropertyRegistryRecord can be created with valid data', () => {
        const record: PropertyRegistryRecord = {
            idProvinc: '123456',
            isNew: true,
            dateEntree: 20230101,
            anrole: 2023,
            codeUtilisation: 1000,
            codeMun: 'MTL',
            landWidthM: 10.5,
            landAreaSqM: 150.75,
            buildingLevels: 3,
            buildingStartDate: 20100101,
            buildingStartDateIsEstimated: true,
            buildingLevelsAreaSqM: 450.25,
            codeLienPhysique: 1,
            buildingFlats: 2,
            buildingRentalRooms: 0,
            buildingNonFlatsSpaces: 1,
            valueLand: 250000,
            valueBuilding: 500000,
            valueTotal: 750000,
            geogChangedEntranceAligned: false,
            geogChangedEntranceAlignedDistanceM: 0,
            valueChanged: true,
            postalCode: 'H2X 1Y2',
            nonContiguousAddresses: false,
            addresses: ['123 Main St', '125 Main St'],
            addressesText: '123-125 Main St',
            codeUtilisationDescription: 'Residential',
            countAddresses: 2,
            mat18BuildingId: 12345,
            mat18LocalId: 67890,
            countLocalsInBuilding: 3,
            countFlatsInBuilding: 2,
            geogApproximate: false,
            geogApproximateMaxErrorDistanceM: 100,
            geogApproximateNote: 'Note',
            addressesCount: 2,
            isInOdMontreal: true,
            isIgnored: false,
            geog: samplePoint,
        };

        expect(record).toBeDefined();
        expect(record.idProvinc).toBe('123456');
        expect(record.geog?.coordinates).toEqual([-73.567, 45.501]);
    });

    // Test the db record type (without geog)
    test('DbPropertyRegistryRecord can be created with valid data', () => {
        const dbRecord: DbPropertyRegistryRecord = {
            id_provinc: '123456',
            is_new: true,
            date_entree: 20230101,
            anrole: 2023,
            code_utilisation: 1000,
            code_mun: 'MTL',
            land_width_m: 10.5,
            land_area_sq_m: 150.75,
            building_levels: 3,
            building_start_date: 20100101,
            building_start_date_is_estimated: true,
            building_levels_area_sq_m: 450.25,
            code_lien_physique: 1,
            building_flats: 2,
            building_rental_rooms: 0,
            building_non_flats_spaces: 1,
            value_land: 250000,
            value_building: 500000,
            value_total: 750000,
            geog_changed_entrance_aligned: false,
            geog_changed_entrance_aligned_distance_m: 0,
            value_changed: true,
            postal_code: 'H2X 1Y2',
            non_contiguous_addresses: false,
            addresses: ['123 Main St', '125 Main St'],
            addresses_text: '123-125 Main St',
            code_utilisation_description: 'Residential',
            count_addresses: 2,
            mat18_building_id: 12345,
            mat18_local_id: 67890,
            count_locals_in_building: 3,
            count_flats_in_building: 2,
            geog_approximate: false,
            geog_approximate_max_error_distance_m: 100,
            geog_approximate_note: 'Note',
            addresses_count: 2,
            is_in_od_montreal: true,
            is_ignored: false,
        };

        expect(dbRecord).toBeDefined();
        expect(dbRecord.id_provinc).toBe('123456');
    });

    // Test the geog as point db record type
    test('DbPropertyRegistryRecordGeogAsPoint can be created with valid data', () => {
        const dbRecord: DbPropertyRegistryRecordGeogAsPoint = {
            id_provinc: '123456',
            is_new: true,
            date_entree: 20230101,
            anrole: 2023,
            code_utilisation: 1000,
            code_mun: 'MTL',
            land_width_m: 10.5,
            land_area_sq_m: 150.75,
            building_levels: 3,
            building_start_date: 20100101,
            building_start_date_is_estimated: true,
            building_levels_area_sq_m: 450.25,
            code_lien_physique: 1,
            building_flats: 2,
            building_rental_rooms: 0,
            building_non_flats_spaces: 1,
            value_land: 250000,
            value_building: 500000,
            value_total: 750000,
            geog_changed_entrance_aligned: false,
            geog_changed_entrance_aligned_distance_m: 0,
            value_changed: true,
            postal_code: 'H2X 1Y2',
            non_contiguous_addresses: false,
            addresses: ['123 Main St', '125 Main St'],
            addresses_text: '123-125 Main St',
            code_utilisation_description: 'Residential',
            count_addresses: 2,
            mat18_building_id: 12345,
            mat18_local_id: 67890,
            count_locals_in_building: 3,
            count_flats_in_building: 2,
            geog_approximate: false,
            geog_approximate_max_error_distance_m: 100,
            geog_approximate_note: 'Note',
            addresses_count: 2,
            is_in_od_montreal: true,
            is_ignored: false,
            geog: samplePoint,
        };

        expect(dbRecord).toBeDefined();
        expect(dbRecord.id_provinc).toBe('123456');
        expect(dbRecord.geog?.coordinates).toEqual([-73.567, 45.501]);
    });

    // Test the geog as text db record type
    test('DbPropertyRegistryRecordGeogAsText can be created with valid data', () => {
        const dbRecord: DbPropertyRegistryRecordGeogAsText = {
            id_provinc: '123456',
            is_new: true,
            date_entree: 20230101,
            anrole: 2023,
            code_utilisation: 1000,
            code_mun: 'MTL',
            land_width_m: 10.5,
            land_area_sq_m: 150.75,
            building_levels: 3,
            building_start_date: 20100101,
            building_start_date_is_estimated: true,
            building_levels_area_sq_m: 450.25,
            code_lien_physique: 1,
            building_flats: 2,
            building_rental_rooms: 0,
            building_non_flats_spaces: 1,
            value_land: 250000,
            value_building: 500000,
            value_total: 750000,
            geog_changed_entrance_aligned: false,
            geog_changed_entrance_aligned_distance_m: 0,
            value_changed: true,
            postal_code: 'H2X 1Y2',
            non_contiguous_addresses: false,
            addresses_text: '123-125 Main St',
            code_utilisation_description: 'Residential',
            count_addresses: 2,
            mat18_building_id: 12345,
            mat18_local_id: 67890,
            count_locals_in_building: 3,
            count_flats_in_building: 2,
            geog_approximate: false,
            geog_approximate_max_error_distance_m: 100,
            geog_approximate_note: 'Note',
            addresses_count: 2,
            is_in_od_montreal: true,
            is_ignored: false,
            geog: 'POINT(-73.567 45.501)',
        };

        expect(dbRecord).toBeDefined();
        expect(dbRecord.id_provinc).toBe('123456');
        expect(dbRecord.geog).toContain('POINT');
    });
});
