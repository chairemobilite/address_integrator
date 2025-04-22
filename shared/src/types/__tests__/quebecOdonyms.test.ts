import { describe, test, expect } from 'vitest';

import {
    OfficialOdonymRecord,
    DesofficializedOdonymRecord,
    DbOfficialOdonymRecord,
    DbDesofficializedOdonymRecord,
    OfficialOdonymCsvRecord,
    DesofficializedOdonymCsvRecord,
} from '../quebecOdonyms.js';

describe('QuebecOdonyms Types', () => {
    test('OfficialOdonymRecord can be created with valid data', () => {
        const record: OfficialOdonymRecord = {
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

        expect(record).toBeDefined();
        expect(record.id).toBe(123);
        expect(record.name).toBe('Rue Test');
        expect(record.decisionDate).toBeInstanceOf(Date);
        expect(record.publicationDate).toBeInstanceOf(Date);
    });

    test('DesofficializedOdonymRecord can be created with valid data', () => {
        const record: DesofficializedOdonymRecord = {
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

        expect(record).toBeDefined();
        expect(record.id).toBe(456);
        expect(record.formerOfficialName).toBe('Old Street Name');
        expect(record.decisionDate).toBeInstanceOf(Date);
    });

    test('DbOfficialOdonymRecord can be created with valid data', () => {
        const record: DbOfficialOdonymRecord = {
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

        expect(record).toBeDefined();
        expect(record.id).toBe(123);
        expect(record.name).toBe('Rue Test');
        expect(record.decision_date).toBeInstanceOf(Date);
        expect(record.publication_date).toBeInstanceOf(Date);
    });

    test('DbDesofficializedOdonymRecord can be created with valid data', () => {
        const record: DbDesofficializedOdonymRecord = {
            id: 123,
            original_id: 456,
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

        expect(record).toBeDefined();
        expect(record.id).toBe(123);
        expect(record.original_id).toBe(456);
        expect(record.former_official_name).toBe('Old Street Name');
        expect(record.decision_date).toBeInstanceOf(Date);
    });

    test('OfficialOdonymCsvRecord can be created with valid data', () => {
        const record: OfficialOdonymCsvRecord = {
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

        expect(record).toBeDefined();
        expect(record.Identifiant).toBe(123);
        expect(record.Toponyme).toBe('Rue Test');
        expect(record.Date_decision).toBe('2023-01-01');
        expect(record.Date_parution).toBe('2023-01-15');
    });

    test('DesofficializedOdonymCsvRecord can be created with valid data', () => {
        const record: DesofficializedOdonymCsvRecord = {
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

        expect(record).toBeDefined();
        expect(record.Identifiant).toBe(456);
        expect(record.Ancien_nom_officiel).toBe('Old Street Name');
        expect(record.Date_decision).toBe('2023-02-01');
    });
});
