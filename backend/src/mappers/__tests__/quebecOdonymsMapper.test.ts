import { describe, test, expect } from 'vitest';
import {
    csvOfficialToDb,
    csvDesofficializedToDb,
    fromDbOfficial,
    fromDbDesofficialized,
    officialToDb,
    desofficializedToDb,
} from '../quebecOdonymsMapper.js';
import {
    OfficialOdonymRecord,
    DesofficializedOdonymRecord,
    DbOfficialOdonymRecord,
    DbDesofficializedOdonymRecord,
    OfficialOdonymCsvRecord,
    DesofficializedOdonymCsvRecord,
} from 'shared/src/types/quebecOdonyms.js';

describe('quebecOdonymsMapper', () => {
    // Sample data for tests
    const testOfficialCsvRecord: OfficialOdonymCsvRecord = {
        Identifiant: 123,
        Toponyme: 'Rue Test',
        Numero_MTQ: 'MTQ-123',
        Type_entite: 'Rue',
        Code_geographique: 12345,
        Municipalite: 'Test City',
        Designation: 'Ville',
        Code_geographique_avant_fusion: 12340,
        Municipalite_avant_fusion: 'Old Test City',
        Designation_avant_fusion: 'Village',
        Date_decision: '2023-01-01',
        Date_parution: '2023-01-15',
        Origine_linguistique: 'Français',
        Partie_specifique: 'Test',
        Partie_generique: 'Rue',
        Sexe: 'M',
    };

    const testDesofficializedCsvRecord: DesofficializedOdonymCsvRecord = {
        Identifiant: 456,
        Ancien_nom_officiel: 'Old Street Name',
        Identifiant_du_nom_officiel: 123,
        Nom_officiel: 'Rue Test',
        Type_entite: 'Rue',
        Code_geographique: 12345,
        Municipalite: 'Test City',
        Designation: 'Ville',
        Code_geographique_avant_fusion: 12340,
        Municipalite_avant_fusion: 'Old Test City',
        Designation_avant_fusion: 'Village',
        Date_decision: '2023-02-01',
        Origine_linguistique: 'Français',
        Partie_specifique: 'Old',
        Partie_generique: 'Street',
        Sexe: 'F',
    };

    const testOfficialRecord: OfficialOdonymRecord = {
        id: 123,
        name: 'Rue Test',
        mtqNumber: 'MTQ-123',
        entityType: 'Rue',
        geographicCode: 12345,
        municipality: 'Test City',
        designation: 'Ville',
        geographicCodeBeforeMerger: 12340,
        municipalityBeforeMerger: 'Old Test City',
        designationBeforeMerger: 'Village',
        decisionDate: new Date('2023-01-01'),
        publicationDate: new Date('2023-01-15'),
        linguisticOrigin: 'Français',
        specificPart: 'Test',
        genericPart: 'Rue',
        gender: 'M',
    };

    const testDesofficializedRecord: DesofficializedOdonymRecord = {
        id: 456,
        originalId: 123,
        formerOfficialName: 'Old Street Name',
        officialNameId: 123,
        officialName: 'Rue Test',
        entityType: 'Rue',
        geographicCode: 12345,
        municipality: 'Test City',
        designation: 'Ville',
        geographicCodeBeforeMerger: 12340,
        municipalityBeforeMerger: 'Old Test City',
        designationBeforeMerger: 'Village',
        decisionDate: new Date('2023-02-01'),
        linguisticOrigin: 'Français',
        specificPart: 'Old',
        genericPart: 'Street',
        gender: 'F',
    };

    const testOfficialDbRecord: DbOfficialOdonymRecord = {
        id: 123,
        name: 'Rue Test',
        mtq_number: 'MTQ-123',
        entity_type: 'Rue',
        geographic_code: 12345,
        municipality: 'Test City',
        designation: 'Ville',
        geographic_code_before_merger: 12340,
        municipality_before_merger: 'Old Test City',
        designation_before_merger: 'Village',
        decision_date: new Date('2023-01-01'),
        publication_date: new Date('2023-01-15'),
        linguistic_origin: 'Français',
        specific_part: 'Test',
        generic_part: 'Rue',
        gender: 'M',
    };

    const testDesofficializedDbRecord: DbDesofficializedOdonymRecord = {
        id: 456,
        original_id: 123,
        former_official_name: 'Old Street Name',
        official_name_id: 123,
        official_name: 'Rue Test',
        entity_type: 'Rue',
        geographic_code: 12345,
        municipality: 'Test City',
        designation: 'Ville',
        geographic_code_before_merger: 12340,
        municipality_before_merger: 'Old Test City',
        designation_before_merger: 'Village',
        decision_date: new Date('2023-02-01'),
        linguistic_origin: 'Français',
        specific_part: 'Old',
        generic_part: 'Street',
        gender: 'F',
    };

    // Tests for CSV to DB record mapping
    test('csvOfficialToDb converts CSV record to DB record', () => {
        const result = csvOfficialToDb(testOfficialCsvRecord);

        expect(result.id).toBe(testOfficialCsvRecord.Identifiant);
        expect(result.name).toBe(testOfficialCsvRecord.Toponyme);
        expect(result.mtq_number).toBe(testOfficialCsvRecord.Numero_MTQ);
        expect(result.entity_type).toBe(testOfficialCsvRecord.Type_entite);
        expect(result.geographic_code).toBe(testOfficialCsvRecord.Code_geographique);
        expect(result.municipality).toBe(testOfficialCsvRecord.Municipalite);
        expect(result.designation).toBe(testOfficialCsvRecord.Designation);
        expect(result.geographic_code_before_merger).toBe(
            testOfficialCsvRecord.Code_geographique_avant_fusion
        );
        expect(result.municipality_before_merger).toBe(
            testOfficialCsvRecord.Municipalite_avant_fusion
        );
        expect(result.designation_before_merger).toBe(
            testOfficialCsvRecord.Designation_avant_fusion
        );
        expect(result.decision_date).toEqual(new Date(testOfficialCsvRecord.Date_decision));
        expect(result.publication_date).toEqual(new Date(testOfficialCsvRecord.Date_parution));
        expect(result.linguistic_origin).toBe(testOfficialCsvRecord.Origine_linguistique);
        expect(result.specific_part).toBe(testOfficialCsvRecord.Partie_specifique);
        expect(result.generic_part).toBe(testOfficialCsvRecord.Partie_generique);
        expect(result.gender).toBe(testOfficialCsvRecord.Sexe);
    });

    test('csvDesofficializedToDb converts CSV record to DB record', () => {
        const result = csvDesofficializedToDb(testDesofficializedCsvRecord);

        expect(result.id).toBeUndefined();
        expect(result.original_id).toBe(testDesofficializedCsvRecord.Identifiant);
        expect(result.former_official_name).toBe(testDesofficializedCsvRecord.Ancien_nom_officiel);
        expect(result.official_name_id).toBe(
            testDesofficializedCsvRecord.Identifiant_du_nom_officiel
        );
        expect(result.official_name).toBe(testDesofficializedCsvRecord.Nom_officiel);
        expect(result.entity_type).toBe(testDesofficializedCsvRecord.Type_entite);
        expect(result.geographic_code).toBe(testDesofficializedCsvRecord.Code_geographique);
        expect(result.municipality).toBe(testDesofficializedCsvRecord.Municipalite);
        expect(result.designation).toBe(testDesofficializedCsvRecord.Designation);
        expect(result.geographic_code_before_merger).toBe(
            testDesofficializedCsvRecord.Code_geographique_avant_fusion
        );
        expect(result.municipality_before_merger).toBe(
            testDesofficializedCsvRecord.Municipalite_avant_fusion
        );
        expect(result.designation_before_merger).toBe(
            testDesofficializedCsvRecord.Designation_avant_fusion
        );
        expect(result.decision_date).toEqual(new Date(testDesofficializedCsvRecord.Date_decision));
        expect(result.linguistic_origin).toBe(testDesofficializedCsvRecord.Origine_linguistique);
        expect(result.specific_part).toBe(testDesofficializedCsvRecord.Partie_specifique);
        expect(result.generic_part).toBe(testDesofficializedCsvRecord.Partie_generique);
        expect(result.gender).toBe(testDesofficializedCsvRecord.Sexe);
    });

    // Tests for DB to Record mapping
    test('fromDbOfficial converts snake_case to camelCase', () => {
        const result = fromDbOfficial(testOfficialDbRecord);

        expect(result.id).toBe(testOfficialDbRecord.id);
        expect(result.name).toBe(testOfficialDbRecord.name);
        expect(result.mtqNumber).toBe(testOfficialDbRecord.mtq_number);
        expect(result.entityType).toBe(testOfficialDbRecord.entity_type);
        expect(result.geographicCode).toBe(testOfficialDbRecord.geographic_code);
        expect(result.municipality).toBe(testOfficialDbRecord.municipality);
        expect(result.designation).toBe(testOfficialDbRecord.designation);
        expect(result.geographicCodeBeforeMerger).toBe(
            testOfficialDbRecord.geographic_code_before_merger
        );
        expect(result.municipalityBeforeMerger).toBe(
            testOfficialDbRecord.municipality_before_merger
        );
        expect(result.designationBeforeMerger).toBe(testOfficialDbRecord.designation_before_merger);
        expect(result.decisionDate).toEqual(testOfficialDbRecord.decision_date);
        expect(result.publicationDate).toEqual(testOfficialDbRecord.publication_date);
        expect(result.linguisticOrigin).toBe(testOfficialDbRecord.linguistic_origin);
        expect(result.specificPart).toBe(testOfficialDbRecord.specific_part);
        expect(result.genericPart).toBe(testOfficialDbRecord.generic_part);
        expect(result.gender).toBe(testOfficialDbRecord.gender);
    });

    test('fromDbDesofficialized converts snake_case to camelCase', () => {
        const result = fromDbDesofficialized(testDesofficializedDbRecord);

        expect(result.id).toBe(testDesofficializedDbRecord.id);
        expect(result.originalId).toBe(testDesofficializedDbRecord.original_id);
        expect(result.formerOfficialName).toBe(testDesofficializedDbRecord.former_official_name);
        expect(result.officialNameId).toBe(testDesofficializedDbRecord.official_name_id);
        expect(result.officialName).toBe(testDesofficializedDbRecord.official_name);
        expect(result.entityType).toBe(testDesofficializedDbRecord.entity_type);
        expect(result.geographicCode).toBe(testDesofficializedDbRecord.geographic_code);
        expect(result.municipality).toBe(testDesofficializedDbRecord.municipality);
        expect(result.designation).toBe(testDesofficializedDbRecord.designation);
        expect(result.geographicCodeBeforeMerger).toBe(
            testDesofficializedDbRecord.geographic_code_before_merger
        );
        expect(result.municipalityBeforeMerger).toBe(
            testDesofficializedDbRecord.municipality_before_merger
        );
        expect(result.designationBeforeMerger).toBe(
            testDesofficializedDbRecord.designation_before_merger
        );
        expect(result.decisionDate).toEqual(testDesofficializedDbRecord.decision_date);
        expect(result.linguisticOrigin).toBe(testDesofficializedDbRecord.linguistic_origin);
        expect(result.specificPart).toBe(testDesofficializedDbRecord.specific_part);
        expect(result.genericPart).toBe(testDesofficializedDbRecord.generic_part);
        expect(result.gender).toBe(testDesofficializedDbRecord.gender);
    });

    // Tests for Record to DB mapping
    test('officialToDb converts camelCase to snake_case', () => {
        const result = officialToDb(testOfficialRecord);

        expect(result.id).toBe(testOfficialRecord.id);
        expect(result.name).toBe(testOfficialRecord.name);
        expect(result.mtq_number).toBe(testOfficialRecord.mtqNumber);
        expect(result.entity_type).toBe(testOfficialRecord.entityType);
        expect(result.geographic_code).toBe(testOfficialRecord.geographicCode);
        expect(result.municipality).toBe(testOfficialRecord.municipality);
        expect(result.designation).toBe(testOfficialRecord.designation);
        expect(result.geographic_code_before_merger).toBe(
            testOfficialRecord.geographicCodeBeforeMerger
        );
        expect(result.municipality_before_merger).toBe(testOfficialRecord.municipalityBeforeMerger);
        expect(result.designation_before_merger).toBe(testOfficialRecord.designationBeforeMerger);
        expect(result.decision_date).toEqual(testOfficialRecord.decisionDate);
        expect(result.publication_date).toEqual(testOfficialRecord.publicationDate);
        expect(result.linguistic_origin).toBe(testOfficialRecord.linguisticOrigin);
        expect(result.specific_part).toBe(testOfficialRecord.specificPart);
        expect(result.generic_part).toBe(testOfficialRecord.genericPart);
        expect(result.gender).toBe(testOfficialRecord.gender);
    });

    test('desofficializedToDb converts camelCase to snake_case', () => {
        const result = desofficializedToDb(testDesofficializedRecord);

        expect(result.id).toBe(testDesofficializedRecord.id);
        expect(result.original_id).toBe(testDesofficializedRecord.originalId);
        expect(result.former_official_name).toBe(testDesofficializedRecord.formerOfficialName);
        expect(result.official_name_id).toBe(testDesofficializedRecord.officialNameId);
        expect(result.official_name).toBe(testDesofficializedRecord.officialName);
        expect(result.entity_type).toBe(testDesofficializedRecord.entityType);
        expect(result.geographic_code).toBe(testDesofficializedRecord.geographicCode);
        expect(result.municipality).toBe(testDesofficializedRecord.municipality);
        expect(result.designation).toBe(testDesofficializedRecord.designation);
        expect(result.geographic_code_before_merger).toBe(
            testDesofficializedRecord.geographicCodeBeforeMerger
        );
        expect(result.municipality_before_merger).toBe(
            testDesofficializedRecord.municipalityBeforeMerger
        );
        expect(result.designation_before_merger).toBe(
            testDesofficializedRecord.designationBeforeMerger
        );
        expect(result.decision_date).toEqual(testDesofficializedRecord.decisionDate);
        expect(result.linguistic_origin).toBe(testDesofficializedRecord.linguisticOrigin);
        expect(result.specific_part).toBe(testDesofficializedRecord.specificPart);
        expect(result.generic_part).toBe(testDesofficializedRecord.genericPart);
        expect(result.gender).toBe(testDesofficializedRecord.gender);
    });

    // Round trip tests
    test('Round trip conversion for official records preserves data', () => {
        const dbConverted = officialToDb(testOfficialRecord);
        const recordRoundTrip = fromDbOfficial(dbConverted);

        expect(recordRoundTrip).toEqual(testOfficialRecord);
    });

    test('Round trip conversion for desofficialized records preserves data', () => {
        const dbConverted = desofficializedToDb(testDesofficializedRecord);
        const recordRoundTrip = fromDbDesofficialized(dbConverted);

        expect(recordRoundTrip).toEqual(testDesofficializedRecord);
    });
});
