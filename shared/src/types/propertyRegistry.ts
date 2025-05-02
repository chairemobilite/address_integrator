export type PropertyRegistryRecord = {
    idProvinc: string;

    isNew?: boolean;
    dateEntree?: number;
    anrole?: number;
    codeUtilisation?: number;
    codeMun?: string;
    landWidthM?: number;
    landAreaSqM?: number;
    buildingLevels?: number;
    buildingStartDate?: number;
    buildingStartDateIsEstimated?: boolean;
    buildingLevelsAreaSqM?: number;
    codeLienPhysique?: number;
    buildingFlats?: number;
    buildingRentalRooms?: number;
    buildingNonFlatsSpaces?: number;
    valueLand?: number;
    valueBuilding?: number;
    valueTotal?: number;
    geogChangedEntranceAligned?: boolean;
    geogChangedEntranceAlignedDistanceM?: number;
    valueChanged?: boolean;
    postalCode?: string;
    nonContiguousAddresses?: boolean;
    addresses?: string[];
    addressesText?: string;
    codeUtilisationDescription?: string;
    countAddresses?: number;
    mat18BuildingId?: number;
    mat18LocalId?: number;
    countLocalsInBuilding?: number;
    countFlatsInBuilding?: number;
    geogApproximate?: boolean;
    geogApproximateMaxErrorDistanceM?: number;
    geogApproximateNote?: string;
    addressesCount?: number;
    isInOdMontreal?: boolean;
    isIgnored?: boolean;

    geog?: GeoJSON.Point;
};

export type DbPropertyRegistryRecord = {
    // exported only for testing, you should use DbPropertyRegistryRecordGeogAsPoint or DbPropertyRegistryRecordGeogAsText
    id_provinc: string;

    is_new?: boolean;
    date_entree?: number;
    anrole?: number;
    code_utilisation?: number;
    code_mun?: string;
    land_width_m?: number;
    land_area_sq_m?: number;
    building_levels?: number;
    building_start_date?: number;
    building_start_date_is_estimated?: boolean;
    building_levels_area_sq_m?: number;
    code_lien_physique?: number;
    building_flats?: number;
    building_rental_rooms?: number;
    building_non_flats_spaces?: number;
    value_land?: number;
    value_building?: number;
    value_total?: number;
    geog_changed_entrance_aligned?: boolean;
    geog_changed_entrance_aligned_distance_m?: number;
    value_changed?: boolean;
    postal_code?: string;
    non_contiguous_addresses?: boolean;
    addresses?: string[];
    addresses_text?: string;
    code_utilisation_description?: string;
    count_addresses?: number;
    mat18_building_id?: number;
    mat18_local_id?: number;
    count_locals_in_building?: number;
    count_flats_in_building?: number;
    geog_approximate?: boolean;
    geog_approximate_max_error_distance_m?: number;
    geog_approximate_note?: string;
    addresses_count?: number;
    is_in_od_montreal?: boolean;
    is_ignored?: boolean;
};

export type DbPropertyRegistryRecordGeogAsPoint = DbPropertyRegistryRecord & {
    geog?: GeoJSON.Point;
};

export type DbPropertyRegistryRecordGeogAsText = DbPropertyRegistryRecord & {
    geog?: string;
};
