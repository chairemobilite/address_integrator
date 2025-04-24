import * as wkx from 'wkx';
import { point as turfPoint } from '@turf/turf';
import {
    DbStatCanOdaRecordGeogAsPoint,
    DbStatCanOdaRecordGeogAsText,
    StatCanOdaCsvRecord,
    StatCanOdaRecord,
} from 'shared/src/types/statCanOda.js';

export function fromDbAsPoint(dbRecord: DbStatCanOdaRecordGeogAsPoint): StatCanOdaRecord {
    return {
        id: dbRecord.id,
        originalId: dbRecord.original_id,
        // Data source tracking
        groupId: dbRecord.group_id,
        sourceId: dbRecord.source_id,
        providerId: dbRecord.provider_id,
        provider: dbRecord.provider,
        csdId: dbRecord.csd_id,
        csdName: dbRecord.csd_name,

        // Address components
        unitNumberWithSuffix: dbRecord.unit_number_with_suffix,
        civicNumberWithSuffix: dbRecord.civic_number_with_suffix,
        fullStreetName: dbRecord.full_street_name,
        streetName: dbRecord.street_name,
        streetType: dbRecord.street_type,
        streetDirection: dbRecord.street_direction,
        fullAddress: dbRecord.full_address,
        city: dbRecord.city,
        cityImputed: dbRecord.city_imputed,
        streetNameImputed: dbRecord.street_name_imputed,
        streetTypeImputed: dbRecord.street_type_imputed,
        streetDirectionImputed: dbRecord.street_direction_imputed,
        postalCode: dbRecord.postal_code,

        // Geographic data
        geog: dbRecord.geog,

        // Timestamps
        createdAt: dbRecord.created_at,
        updatedAt: dbRecord.updated_at,
    };
}

export function toDbAsPoint(record: StatCanOdaRecord): DbStatCanOdaRecordGeogAsPoint {
    return {
        id: record.id,
        original_id: record.originalId,
        // Data source tracking
        group_id: record.groupId,
        source_id: record.sourceId,
        provider_id: record.providerId,
        provider: record.provider,
        csd_id: record.csdId,
        csd_name: record.csdName,

        // Address components
        unit_number_with_suffix: record.unitNumberWithSuffix,
        civic_number_with_suffix: record.civicNumberWithSuffix,
        full_street_name: record.fullStreetName,
        street_name: record.streetName,
        street_type: record.streetType,
        street_direction: record.streetDirection,
        full_address: record.fullAddress,
        city: record.city,
        city_imputed: record.cityImputed,
        street_name_imputed: record.streetNameImputed,
        street_type_imputed: record.streetTypeImputed,
        street_direction_imputed: record.streetDirectionImputed,
        postal_code: record.postalCode,

        // Geographic data
        geog: record.geog,

        // Timestamps
        created_at: record.createdAt,
        updated_at: record.updatedAt,
    };
}

/**
 * Converts a StatCanOdaRecord to a DbStatCanOdaRecordGeogAsText
 * @param record The StatCanOdaRecord to convert
 * @returns A DbStatCanOdaRecordGeogAsText object
 */
export const toDbAsText = (record: StatCanOdaRecord): DbStatCanOdaRecordGeogAsText => {
    const dbRecord: DbStatCanOdaRecordGeogAsPoint = toDbAsPoint(record);
    return {
        ...dbRecord,
        geog: record.geog
            ? wkx.Geometry.parseGeoJSON(record.geog).toWkb().toString('hex')
            : undefined,
    } as DbStatCanOdaRecordGeogAsText;
};

/**
 * Converts a CSV record to a database record
 * @param csvRecord The raw CSV data
 * @returns A database record ready to be inserted
 */
export function csvToDbAsText(
    csvRecord: StatCanOdaCsvRecord,
    id?: number
): DbStatCanOdaRecordGeogAsText {
    const geojson =
        csvRecord.longitude && csvRecord.latitude
            ? turfPoint([csvRecord.longitude, csvRecord.latitude]).geometry
            : undefined;

    return {
        id,
        original_id: csvRecord.id,
        // Data source tracking
        group_id: csvRecord.group_id,
        source_id: csvRecord.source_id ? csvRecord.source_id : undefined,
        provider_id: csvRecord.pruid ? csvRecord.pruid : undefined,
        provider: csvRecord.provider,
        csd_id: csvRecord.csduid ? csvRecord.csduid : undefined,
        csd_name: csvRecord.csdname,

        // Address components
        unit_number_with_suffix: csvRecord.unit,
        civic_number_with_suffix: csvRecord.street_no,
        full_street_name: csvRecord.street,
        street_name: csvRecord.str_name,
        street_type: csvRecord.str_type,
        street_direction: csvRecord.str_dir,
        full_address: csvRecord.full_addr,
        city: csvRecord.city,
        city_imputed: csvRecord.city_pcs,
        street_name_imputed: csvRecord.str_name_pcs,
        street_type_imputed: csvRecord.str_type_pcs,
        street_direction_imputed: csvRecord.str_dir_pcs,
        postal_code: csvRecord.postal_code,

        geog: geojson ? wkx.Geometry.parseGeoJSON(geojson).toWkb().toString('hex') : undefined,
    } as DbStatCanOdaRecordGeogAsText;
}
