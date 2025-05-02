import wkx from 'wkx';
import type {
    PropertyRegistryRecord,
    DbPropertyRegistryRecordGeogAsPoint,
    DbPropertyRegistryRecordGeogAsText,
} from 'shared/src/types/propertyRegistry.js';

export const fromDbAsPoint = (
    dbRecord: DbPropertyRegistryRecordGeogAsPoint
): PropertyRegistryRecord => {
    return {
        idProvinc: dbRecord.id_provinc,
        geog: dbRecord.geog,
        isNew: dbRecord.is_new,
        dateEntree: dbRecord.date_entree,
        anrole: dbRecord.anrole,
        codeUtilisation: dbRecord.code_utilisation,
        codeMun: dbRecord.code_mun,
        landWidthM: dbRecord.land_width_m,
        landAreaSqM: dbRecord.land_area_sq_m,
        buildingLevels: dbRecord.building_levels,
        buildingStartDate: dbRecord.building_start_date,
        buildingStartDateIsEstimated: dbRecord.building_start_date_is_estimated,
        buildingLevelsAreaSqM: dbRecord.building_levels_area_sq_m,
        codeLienPhysique: dbRecord.code_lien_physique,
        buildingFlats: dbRecord.building_flats,
        buildingRentalRooms: dbRecord.building_rental_rooms,
        buildingNonFlatsSpaces: dbRecord.building_non_flats_spaces,
        valueLand: dbRecord.value_land,
        valueBuilding: dbRecord.value_building,
        valueTotal: dbRecord.value_total,
        geogChangedEntranceAligned: dbRecord.geog_changed_entrance_aligned,
        geogChangedEntranceAlignedDistanceM: dbRecord.geog_changed_entrance_aligned_distance_m,
        valueChanged: dbRecord.value_changed,
        postalCode: dbRecord.postal_code,
        nonContiguousAddresses: dbRecord.non_contiguous_addresses,
        addresses: dbRecord.addresses,
        addressesText: dbRecord.addresses_text,
        codeUtilisationDescription: dbRecord.code_utilisation_description,
        countAddresses: dbRecord.count_addresses,
        mat18BuildingId: dbRecord.mat18_building_id,
        mat18LocalId: dbRecord.mat18_local_id,
        countLocalsInBuilding: dbRecord.count_locals_in_building,
        countFlatsInBuilding: dbRecord.count_flats_in_building,
        geogApproximate: dbRecord.geog_approximate,
        geogApproximateMaxErrorDistanceM: dbRecord.geog_approximate_max_error_distance_m,
        geogApproximateNote: dbRecord.geog_approximate_note,
        addressesCount: dbRecord.addresses_count,
        isInOdMontreal: dbRecord.is_in_od_montreal,
        isIgnored: dbRecord.is_ignored,
    };
};

export const toDbAsPoint = (
    record: PropertyRegistryRecord
): DbPropertyRegistryRecordGeogAsPoint => {
    return {
        id_provinc: record.idProvinc,
        geog: record.geog,
        is_new: record.isNew,
        date_entree: record.dateEntree,
        anrole: record.anrole,
        code_utilisation: record.codeUtilisation,
        code_mun: record.codeMun,
        land_width_m: record.landWidthM,
        land_area_sq_m: record.landAreaSqM,
        building_levels: record.buildingLevels,
        building_start_date: record.buildingStartDate,
        building_start_date_is_estimated: record.buildingStartDateIsEstimated,
        building_levels_area_sq_m: record.buildingLevelsAreaSqM,
        code_lien_physique: record.codeLienPhysique,
        building_flats: record.buildingFlats,
        building_rental_rooms: record.buildingRentalRooms,
        building_non_flats_spaces: record.buildingNonFlatsSpaces,
        value_land: record.valueLand,
        value_building: record.valueBuilding,
        value_total: record.valueTotal,
        geog_changed_entrance_aligned: record.geogChangedEntranceAligned,
        geog_changed_entrance_aligned_distance_m: record.geogChangedEntranceAlignedDistanceM,
        value_changed: record.valueChanged,
        postal_code: record.postalCode,
        non_contiguous_addresses: record.nonContiguousAddresses,
        addresses: record.addresses,
        addresses_text: record.addressesText,
        code_utilisation_description: record.codeUtilisationDescription,
        count_addresses: record.countAddresses,
        mat18_building_id: record.mat18BuildingId,
        mat18_local_id: record.mat18LocalId,
        count_locals_in_building: record.countLocalsInBuilding,
        count_flats_in_building: record.countFlatsInBuilding,
        geog_approximate: record.geogApproximate,
        geog_approximate_max_error_distance_m: record.geogApproximateMaxErrorDistanceM,
        geog_approximate_note: record.geogApproximateNote,
        addresses_count: record.addressesCount,
        is_in_od_montreal: record.isInOdMontreal,
        is_ignored: record.isIgnored,
    };
};

/**
 * Converts a PropertyRegistryRecord to a DbPropertyRegistryRecordGeogAsText
 * @param record The PropertyRegistryRecord to convert
 * @returns A DbPropertyRegistryRecordGeogAsText object
 */
export const toDbAsText = (record: PropertyRegistryRecord): DbPropertyRegistryRecordGeogAsText => {
    const dbRecord: DbPropertyRegistryRecordGeogAsPoint = toDbAsPoint(record);
    return {
        ...dbRecord,
        geog: record.geog
            ? wkx.Geometry.parseGeoJSON(record.geog).toWkb().toString('hex')
            : undefined,
    } as DbPropertyRegistryRecordGeogAsText;
};
