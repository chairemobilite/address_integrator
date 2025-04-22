import {
    OfficialOdonymRecord,
    DesofficializedOdonymRecord,
    DbOfficialOdonymRecord,
    DbDesofficializedOdonymRecord,
    OfficialOdonymCsvRecord,
    DesofficializedOdonymCsvRecord,
} from 'shared/src/types/quebecOdonyms.js';

export function csvOfficialToDb(csvRecord: OfficialOdonymCsvRecord): DbOfficialOdonymRecord {
    return {
        id: csvRecord.Identifiant,
        name: csvRecord.Toponyme,
        mtq_number: csvRecord.Numero_MTQ,
        entity_type: csvRecord.Type_entite,
        geographic_code: csvRecord.Code_geographique,
        municipality: csvRecord.Municipalite,
        designation: csvRecord.Designation,
        geographic_code_before_merger: csvRecord.Code_geographique_avant_fusion,
        municipality_before_merger: csvRecord.Municipalite_avant_fusion,
        designation_before_merger: csvRecord.Designation_avant_fusion,
        decision_date: new Date(csvRecord.Date_decision),
        publication_date: new Date(csvRecord.Date_parution),
        linguistic_origin: csvRecord.Origine_linguistique,
        specific_part: csvRecord.Partie_specifique,
        generic_part: csvRecord.Partie_generique,
        gender: csvRecord.Sexe,
    };
}

export function csvDesofficializedToDb(
    csvRecord: DesofficializedOdonymCsvRecord
): DbDesofficializedOdonymRecord {
    return {
        id: undefined,
        original_id: csvRecord.Identifiant,
        former_official_name: csvRecord.Ancien_nom_officiel,
        official_name_id: csvRecord.Identifiant_du_nom_officiel,
        official_name: csvRecord.Nom_officiel,
        entity_type: csvRecord.Type_entite,
        geographic_code: csvRecord.Code_geographique,
        municipality: csvRecord.Municipalite,
        designation: csvRecord.Designation,
        geographic_code_before_merger: csvRecord.Code_geographique_avant_fusion,
        municipality_before_merger: csvRecord.Municipalite_avant_fusion,
        designation_before_merger: csvRecord.Designation_avant_fusion,
        decision_date: new Date(csvRecord.Date_decision),
        linguistic_origin: csvRecord.Origine_linguistique,
        specific_part: csvRecord.Partie_specifique,
        generic_part: csvRecord.Partie_generique,
        gender: csvRecord.Sexe,
    };
}

export function fromDbOfficial(dbRecord: DbOfficialOdonymRecord): OfficialOdonymRecord {
    return {
        id: dbRecord.id,
        name: dbRecord.name,
        mtqNumber: dbRecord.mtq_number,
        entityType: dbRecord.entity_type,
        geographicCode: dbRecord.geographic_code,
        municipality: dbRecord.municipality,
        designation: dbRecord.designation,
        geographicCodeBeforeMerger: dbRecord.geographic_code_before_merger,
        municipalityBeforeMerger: dbRecord.municipality_before_merger,
        designationBeforeMerger: dbRecord.designation_before_merger,
        decisionDate: dbRecord.decision_date,
        publicationDate: dbRecord.publication_date,
        linguisticOrigin: dbRecord.linguistic_origin,
        specificPart: dbRecord.specific_part,
        genericPart: dbRecord.generic_part,
        gender: dbRecord.gender,
    };
}

export function fromDbDesofficialized(
    dbRecord: DbDesofficializedOdonymRecord
): DesofficializedOdonymRecord {
    return {
        id: dbRecord.id,
        originalId: dbRecord.original_id,
        formerOfficialName: dbRecord.former_official_name,
        officialNameId: dbRecord.official_name_id,
        officialName: dbRecord.official_name,
        entityType: dbRecord.entity_type,
        geographicCode: dbRecord.geographic_code,
        municipality: dbRecord.municipality,
        designation: dbRecord.designation,
        geographicCodeBeforeMerger: dbRecord.geographic_code_before_merger,
        municipalityBeforeMerger: dbRecord.municipality_before_merger,
        designationBeforeMerger: dbRecord.designation_before_merger,
        decisionDate: dbRecord.decision_date,
        linguisticOrigin: dbRecord.linguistic_origin,
        specificPart: dbRecord.specific_part,
        genericPart: dbRecord.generic_part,
        gender: dbRecord.gender,
    };
}

/**
 * Maps an official odonym record to a database record
 * @param record The official odonym record with camelCase field names
 * @returns The database record with snake_case field names
 */
export function officialToDb(record: OfficialOdonymRecord): DbOfficialOdonymRecord {
    return {
        id: record.id,
        name: record.name,
        mtq_number: record.mtqNumber,
        entity_type: record.entityType,
        geographic_code: record.geographicCode,
        municipality: record.municipality,
        designation: record.designation,
        geographic_code_before_merger: record.geographicCodeBeforeMerger,
        municipality_before_merger: record.municipalityBeforeMerger,
        designation_before_merger: record.designationBeforeMerger,
        decision_date: record.decisionDate,
        publication_date: record.publicationDate,
        linguistic_origin: record.linguisticOrigin,
        specific_part: record.specificPart,
        generic_part: record.genericPart,
        gender: record.gender,
    };
}

/**
 * Maps a desofficialized odonym record to a database record
 * @param record The desofficialized odonym record with camelCase field names
 * @returns The database record with snake_case field names
 */
export function desofficializedToDb(
    record: DesofficializedOdonymRecord
): DbDesofficializedOdonymRecord {
    return {
        id: record.id,
        original_id: record.originalId,
        former_official_name: record.formerOfficialName,
        official_name_id: record.officialNameId,
        official_name: record.officialName,
        entity_type: record.entityType,
        geographic_code: record.geographicCode,
        municipality: record.municipality,
        designation: record.designation,
        geographic_code_before_merger: record.geographicCodeBeforeMerger,
        municipality_before_merger: record.municipalityBeforeMerger,
        designation_before_merger: record.designationBeforeMerger,
        decision_date: record.decisionDate,
        linguistic_origin: record.linguisticOrigin,
        specific_part: record.specificPart,
        generic_part: record.genericPart,
        gender: record.gender,
    };
}
