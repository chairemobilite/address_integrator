import { describe, test, expect, vi, beforeEach } from 'vitest';
import wkx from 'wkx';
import { fromDbAsPoint, toDbAsPoint, toDbAsText } from '../propertyRegistryMapper.js';
import {
    PropertyRegistryRecord,
    DbPropertyRegistryRecordGeogAsPoint,
    DbPropertyRegistryRecordGeogAsText,
} from 'shared/src/types/propertyRegistry.js';

// Mock wkx
vi.mock('wkx', () => {
    const mockToWkb = vi.fn().mockReturnValue({
        toString: vi.fn().mockReturnValue('0101000020E6100000A4703D0AD7A35EC0C3F5285C8FC24640'), // point
    });
    const mockParseGeoJSON = vi.fn().mockReturnValue({ toWkb: mockToWkb });
    const mockGeometry = {
        parseGeoJSON: mockParseGeoJSON,
    };
    return {
        __esModule: true,
        default: {
            Geometry: mockGeometry,
        },
    };
});

describe('propertyRegistryMapper', () => {
    beforeEach(() => {
        vi.clearAllMocks();
    });

    // Sample data for tests
    const samplePoint: GeoJSON.Point = {
        type: 'Point',
        coordinates: [-73.567, 45.501],
    };

    const testRecord: PropertyRegistryRecord = {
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
        addressesCount: 2,
        isInOdMontreal: true,
        isIgnored: false,
        geog: samplePoint,
    };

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

    test('toDbAsPoint converts camelCase to snake_case', () => {
        const result = toDbAsPoint(testRecord);

        expect(result.id_provinc).toBe(testRecord.idProvinc);
        expect(result.is_new).toBe(testRecord.isNew);
        expect(result.date_entree).toBe(testRecord.dateEntree);
        expect(result.anrole).toBe(testRecord.anrole);
        expect(result.code_utilisation).toBe(testRecord.codeUtilisation);
        expect(result.code_mun).toBe(testRecord.codeMun);
        expect(result.land_width_m).toBe(testRecord.landWidthM);
        expect(result.land_area_sq_m).toBe(testRecord.landAreaSqM);
        expect(result.building_levels).toBe(testRecord.buildingLevels);
        expect(result.building_start_date).toBe(testRecord.buildingStartDate);
        expect(result.building_start_date_is_estimated).toBe(
            testRecord.buildingStartDateIsEstimated
        );
        expect(result.building_levels_area_sq_m).toBe(testRecord.buildingLevelsAreaSqM);
        expect(result.code_lien_physique).toBe(testRecord.codeLienPhysique);
        expect(result.building_flats).toBe(testRecord.buildingFlats);
        expect(result.building_rental_rooms).toBe(testRecord.buildingRentalRooms);
        expect(result.building_non_flats_spaces).toBe(testRecord.buildingNonFlatsSpaces);
        expect(result.value_land).toBe(testRecord.valueLand);
        expect(result.value_building).toBe(testRecord.valueBuilding);
        expect(result.value_total).toBe(testRecord.valueTotal);
        expect(result.geog_changed_entrance_aligned).toBe(testRecord.geogChangedEntranceAligned);
        expect(result.geog_changed_entrance_aligned_distance_m).toBe(
            testRecord.geogChangedEntranceAlignedDistanceM
        );
        expect(result.value_changed).toBe(testRecord.valueChanged);
        expect(result.postal_code).toBe(testRecord.postalCode);
        expect(result.non_contiguous_addresses).toBe(testRecord.nonContiguousAddresses);
        expect(result.addresses).toEqual(testRecord.addresses);
        expect(result.addresses_text).toBe(testRecord.addressesText);
        expect(result.code_utilisation_description).toBe(testRecord.codeUtilisationDescription);
        expect(result.count_addresses).toBe(testRecord.countAddresses);
        expect(result.mat18_building_id).toBe(testRecord.mat18BuildingId);
        expect(result.mat18_local_id).toBe(testRecord.mat18LocalId);
        expect(result.count_locals_in_building).toBe(testRecord.countLocalsInBuilding);
        expect(result.count_flats_in_building).toBe(testRecord.countFlatsInBuilding);
        expect(result.geog_approximate).toBe(testRecord.geogApproximate);
        expect(result.geog_approximate_max_error_distance_m).toBe(
            testRecord.geogApproximateMaxErrorDistanceM
        );
        expect(result.geog_approximate_note).toBe(testRecord.geogApproximateNote);
        expect(result.addresses_count).toBe(testRecord.addressesCount);
        expect(result.is_in_od_montreal).toBe(testRecord.isInOdMontreal);
        expect(result.is_ignored).toBe(testRecord.isIgnored);
        expect(result.geog).toEqual(testRecord.geog);
    });

    test('fromDbAsPoint converts snake_case to camelCase', () => {
        const result = fromDbAsPoint(dbRecord);

        expect(result.idProvinc).toBe(dbRecord.id_provinc);
        expect(result.isNew).toBe(dbRecord.is_new);
        expect(result.dateEntree).toBe(dbRecord.date_entree);
        expect(result.anrole).toBe(dbRecord.anrole);
        expect(result.codeUtilisation).toBe(dbRecord.code_utilisation);
        expect(result.codeMun).toBe(dbRecord.code_mun);
        expect(result.landWidthM).toBe(dbRecord.land_width_m);
        expect(result.landAreaSqM).toBe(dbRecord.land_area_sq_m);
        expect(result.buildingLevels).toBe(dbRecord.building_levels);
        expect(result.buildingStartDate).toBe(dbRecord.building_start_date);
        expect(result.buildingStartDateIsEstimated).toBe(dbRecord.building_start_date_is_estimated);
        expect(result.buildingLevelsAreaSqM).toBe(dbRecord.building_levels_area_sq_m);
        expect(result.codeLienPhysique).toBe(dbRecord.code_lien_physique);
        expect(result.buildingFlats).toBe(dbRecord.building_flats);
        expect(result.buildingRentalRooms).toBe(dbRecord.building_rental_rooms);
        expect(result.buildingNonFlatsSpaces).toBe(dbRecord.building_non_flats_spaces);
        expect(result.valueLand).toBe(dbRecord.value_land);
        expect(result.valueBuilding).toBe(dbRecord.value_building);
        expect(result.valueTotal).toBe(dbRecord.value_total);
        expect(result.geogChangedEntranceAligned).toBe(dbRecord.geog_changed_entrance_aligned);
        expect(result.geogChangedEntranceAlignedDistanceM).toBe(
            dbRecord.geog_changed_entrance_aligned_distance_m
        );
        expect(result.valueChanged).toBe(dbRecord.value_changed);
        expect(result.postalCode).toBe(dbRecord.postal_code);
        expect(result.nonContiguousAddresses).toBe(dbRecord.non_contiguous_addresses);
        expect(result.addresses).toEqual(dbRecord.addresses);
        expect(result.addressesText).toBe(dbRecord.addresses_text);
        expect(result.codeUtilisationDescription).toBe(dbRecord.code_utilisation_description);
        expect(result.countAddresses).toBe(dbRecord.count_addresses);
        expect(result.mat18BuildingId).toBe(dbRecord.mat18_building_id);
        expect(result.mat18LocalId).toBe(dbRecord.mat18_local_id);
        expect(result.countLocalsInBuilding).toBe(dbRecord.count_locals_in_building);
        expect(result.countFlatsInBuilding).toBe(dbRecord.count_flats_in_building);
        expect(result.geogApproximate).toBe(dbRecord.geog_approximate);
        expect(result.geogApproximateMaxErrorDistanceM).toBe(
            dbRecord.geog_approximate_max_error_distance_m
        );
        expect(result.geogApproximateNote).toBe(dbRecord.geog_approximate_note);
        expect(result.addressesCount).toBe(dbRecord.addresses_count);
        expect(result.isInOdMontreal).toBe(dbRecord.is_in_od_montreal);
        expect(result.isIgnored).toBe(dbRecord.is_ignored);
        expect(result.geog).toEqual(dbRecord.geog);
    });

    test('toDbAsText converts geog to WKB hex', () => {
        const result = toDbAsText(testRecord) as DbPropertyRegistryRecordGeogAsText;

        expect(result.id_provinc).toBe(testRecord.idProvinc);
        expect(wkx.Geometry.parseGeoJSON).toHaveBeenCalledWith(testRecord.geog);
        expect(result.geog).toBe('0101000020E6100000A4703D0AD7A35EC0C3F5285C8FC24640');
    });

    test('toDbAsText handles undefined geog', () => {
        const recordWithoutGeog = { ...testRecord, geog: undefined };
        const result = toDbAsText(recordWithoutGeog);

        expect(result.geog).toBeUndefined();
        expect(wkx.Geometry.parseGeoJSON).not.toHaveBeenCalled();
    });

    test('Round trip conversion preserves data', () => {
        const dbConverted = toDbAsPoint(testRecord);
        const recordRoundTrip = fromDbAsPoint(dbConverted);

        // Check a few key properties to ensure data is preserved
        expect(recordRoundTrip.idProvinc).toBe(testRecord.idProvinc);
        expect(recordRoundTrip.isNew).toBe(testRecord.isNew);
        expect(recordRoundTrip.codeMun).toBe(testRecord.codeMun);
        expect(recordRoundTrip.geog).toEqual(testRecord.geog);
    });
});
