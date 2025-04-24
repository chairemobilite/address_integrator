export type StatCanOdaRecord = {
    id?: number;
    originalId: string;

    // Data source tracking
    groupId?: number;
    sourceId?: number;
    providerId?: number;
    provider?: string;
    csdId?: number;
    csdName?: string;

    // Address components
    unitNumberWithSuffix?: string;
    civicNumberWithSuffix?: string;
    fullStreetName?: string;
    streetName?: string;
    streetType?: string;
    streetDirection?: string;
    fullAddress?: string;
    city?: string;
    cityImputed?: string;
    streetNameImputed?: string;
    streetTypeImputed?: string;
    streetDirectionImputed?: string;
    postalCode?: string;

    // Geographic data
    geog?: GeoJSON.Point;

    // Timestamps
    createdAt?: Date;
    updatedAt?: Date;
};

type DbStatCanOdaRecord = {
    id?: number;
    original_id: string;

    // Data source tracking
    group_id?: number;
    source_id?: number;
    provider_id?: number;
    provider?: string;
    csd_id?: number;
    csd_name?: string;

    // Address components
    unit_number_with_suffix?: string;
    civic_number_with_suffix?: string;
    full_street_name?: string;
    street_name?: string;
    street_type?: string;
    street_direction?: string;
    full_address?: string;
    city?: string;
    city_imputed?: string;
    street_name_imputed?: string;
    street_type_imputed?: string;
    street_direction_imputed?: string;
    postal_code?: string;

    // Timestamps
    created_at?: Date;
    updated_at?: Date;
};

export type DbStatCanOdaRecordGeogAsPoint = DbStatCanOdaRecord & {
    geog?: GeoJSON.Point;
};

export type DbStatCanOdaRecordGeogAsText = Omit<DbStatCanOdaRecord, 'geog'> & {
    geog?: string;
};

/**
 * Type representing the raw CSV data structure from Statistics Canada ODA
 * Based on the original column names in the CSV file
 */
export type StatCanOdaCsvRecord = {
    id: string;
    group_id?: number;
    source_id?: number;
    pruid?: number;
    provider?: string;
    csduid?: number;
    csdname?: string;
    unit?: string;
    street_no?: string;
    street?: string;
    str_name?: string;
    str_type?: string;
    str_dir?: string;
    full_addr?: string;
    city?: string;
    city_pcs?: string;
    str_name_pcs?: string;
    str_type_pcs?: string;
    str_dir_pcs?: string;
    postal_code?: string;
    latitude?: number;
    longitude?: number;
};
