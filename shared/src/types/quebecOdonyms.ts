export type BaseOdonymRecord = {
    entityType: string;
    geographicCode: number;
    municipality: string;
    designation?: string;
    geographicCodeBeforeMerger?: number;
    municipalityBeforeMerger?: string;
    designationBeforeMerger?: string;
    decisionDate: Date;
    linguisticOrigin?: string;
    specificPart?: string;
    genericPart?: string;
    gender?: string;
};

export type OfficialOdonymRecord = BaseOdonymRecord & {
    id: number;
    name: string;
    mtqNumber?: string;
    publicationDate: Date;
};

export type DesofficializedOdonymRecord = BaseOdonymRecord & {
    id: number | undefined; // undefined because it will be created automatically when saving to db (increment)
    originalId: number;
    formerOfficialName: string;
    officialNameId?: number;
    officialName?: string;
};

// Database types (snake_case)
export type DbBaseOdonymRecord = {
    entity_type: string;
    geographic_code: number;
    municipality: string;
    designation?: string;
    geographic_code_before_merger?: number;
    municipality_before_merger?: string;
    designation_before_merger?: string;
    decision_date: Date;
    linguistic_origin?: string;
    specific_part?: string;
    generic_part?: string;
    gender?: string;
};

export type DbOfficialOdonymRecord = DbBaseOdonymRecord & {
    id: number;
    name: string;
    mtq_number?: string;
    publication_date: Date;
};

export type DbDesofficializedOdonymRecord = DbBaseOdonymRecord & {
    id: number | undefined; // undefined because it will be created automatically when saving to db (increment)
    original_id: number;
    former_official_name: string;
    official_name_id?: number;
    official_name?: string;
};

// CSV types (matching file headers)
export type OfficialOdonymCsvRecord = {
    Identifiant: number;
    Toponyme: string;
    Numero_MTQ?: string;
    Type_entite: string;
    Code_geographique: number;
    Municipalite: string;
    Designation?: string;
    Code_geographique_avant_fusion?: number;
    Municipalite_avant_fusion?: string;
    Designation_avant_fusion?: string;
    Date_decision: string;
    Date_parution: string;
    Origine_linguistique?: string;
    Partie_specifique?: string;
    Partie_generique?: string;
    Sexe?: string;
};

export type DesofficializedOdonymCsvRecord = {
    Identifiant: number;
    Ancien_nom_officiel: string;
    Identifiant_du_nom_officiel?: number;
    Nom_officiel?: string;
    Type_entite: string;
    Code_geographique: number;
    Municipalite: string;
    Designation?: string;
    Code_geographique_avant_fusion?: number;
    Municipalite_avant_fusion?: string;
    Designation_avant_fusion?: string;
    Date_decision: string;
    Origine_linguistique?: string;
    Partie_specifique?: string;
    Partie_generique?: string;
    Sexe?: string;
};
