import { describe, test, expect } from 'vitest';

import {
    AdressesQuebecRouteRecord,
    DbAdressesQuebecRouteRecord,
    DbAdressesQuebecRouteRecordGeogAsLineString,
    DbAdressesQuebecRouteRecordGeogAsText,
} from '../adressesQuebecRoutes.js';

// Sample GeoJSON objects for testing
const sampleLineString: GeoJSON.LineString = {
    type: 'LineString',
    coordinates: [
        [-73.5456, 45.5088],
        [-73.5432, 45.5076],
        [-73.5401, 45.506],
    ],
};

describe('AdressesQuebecRoutes Types', () => {
    // Test the main record type
    test('AdressesQuebecRouteRecord can be created with valid data', () => {
        const record: AdressesQuebecRouteRecord = {
            id: 123,
            idRoute: 'RTQ2500000123',
            lastUpdate: '2023-01-15',
            roadRef: 132,
            roadClass: 'Autoroute',
            roadClassMTQ: 'National',
            roadCaracteristic: 'Pavée',
            municipalityNameLeft: 'Montréal',
            municipalityNameRight: 'Longueuil',
            boroughNameLeft: 'Mercier-Hochelaga-Maisonneuve',
            boroughNameRight: 'Mercier-Hochelaga-Maisonneuve',
            streetNameTypeLeft: 'Rue',
            streetNameLinkLeft: 'de',
            streetNameSpecificLeft: 'Sherbrooke',
            streetNameOrientationLeft: 'Est',
            streetNameComposedLeft: 'Rue de Sherbrooke Est',
            streetNameDiscriminantLeft: 'Principale',
            streetNameOfficializedLeft: 'O',
            streetNameTypeRight: 'Rue',
            streetNameLinkRight: 'Rue',
            streetNameSpecificRight: 'Sherbrooke',
            streetNameOrientationRight: 'Est',
            streetNameComposedRight: 'Rue Sherbrooke Est',
            streetNameDiscriminantRight: 'Principale',
            streetNameOfficializedRight: 'O',
            streetNameCivicOddEvenLeft: 'I',
            streetNameCivicOddEvenRight: 'P',
            streetNameCivicNumberMinLeft: 1001,
            streetNameCivicNumberSuffixMinLeft: 'A',
            streetNameCivicNumberMaxLeft: 1999,
            streetNameCivicNumberSuffixMaxLeft: 'C',
            streetNameCivicNumberMinRight: 1000,
            streetNameCivicNumberSuffixMinRight: 'B',
            streetNameCivicNumberMaxRight: 1998,
            streetNameCivicNumberSuffixMaxRight: 'D',
            owner: 'Ministère des Transports du Québec',
            source: 'AQ',
            productId: 'AQ2023-01',
            quality: '1',
            geog: sampleLineString,
        };

        expect(record).toBeDefined();
        expect(record.id).toBe(123);
        expect(record.idRoute).toBe('RTQ2500000123');
        expect(record.geog?.coordinates.length).toBe(3);
    });

    // Test the db record type (without geog)
    test('DbAdressesQuebecRouteRecord can be created with valid data', () => {
        const dbRecord: DbAdressesQuebecRouteRecord = {
            ogc_fid: 123,
            idrte: 'RTQ2500000123',
            version: '2023-01-15',
            norte: 132,
            clsrte: 'Autoroute',
            clsfnction: 'National',
            caractrte: 'Pavée',
            gamunnom: 'Montréal',
            drmunnom: 'Longueuil',
            gaarrnom: 'Mercier-Hochelaga-Maisonneuve',
            drarrnom: 'Nom à droite',
            gaodogener: 'Rue',
            gaodoparti: 'de',
            gaodospeci: 'Sherbrooke',
            gaodoorien: 'Est',
            gaodoreclg: 'Rue de Sherbrooke Est',
            gaododiscr: 'Principale',
            gaodotopos: 'O',
            drodogener: 'Rue',
            drodoparti: 'de',
            drodospeci: 'Sherbrooke',
            drodoorien: 'Est',
            drodoreclg: 'Rue Sherbrooke Est',
            drododiscr: 'Principale',
            drodotopos: 'O',
            gaparite: 'I',
            drparite: 'P',
            gaminadr: 1001,
            gaminsuf: 'A',
            gamaxadr: 1999,
            gamaxsuf: 'C',
            drminadr: 1000,
            drminsuf: 'B',
            drmaxadr: 1998,
            drmaxsuf: 'D',
            gestion: 'Ministère des Transports du Québec',
            producteur: 'AQ',
            idproduct: 'AQ2023-01',
            qualif: '1',
        };

        expect(dbRecord).toBeDefined();
        expect(dbRecord.ogc_fid).toBe(123);
        expect(dbRecord.idrte).toBe('RTQ2500000123');
    });

    // Test the geog as point db record type
    test('DbAdressesQuebecRouteRecordGeogAsLineString can be created with valid data', () => {
        const dbRecord: DbAdressesQuebecRouteRecordGeogAsLineString = {
            ogc_fid: 123,
            idrte: 'RTQ2500000123',
            version: '2023-01-15',
            norte: 132,
            clsrte: 'Autoroute',
            clsfnction: 'National',
            caractrte: 'Pavée',
            gamunnom: 'Montréal',
            drmunnom: 'Longueuil',
            gaarrnom: 'Mercier-Hochelaga-Maisonneuve',
            drarrnom: 'Nom à droite',
            gaodogener: 'Rue',
            gaodoparti: 'de',
            gaodospeci: 'Sherbrooke',
            gaodoorien: 'Est',
            gaodoreclg: 'Rue de Sherbrooke Est',
            gaododiscr: 'Principale',
            gaodotopos: 'O',
            drodogener: 'Rue',
            drodoparti: 'de',
            drodospeci: 'Sherbrooke',
            drodoorien: 'Est',
            drodoreclg: 'Rue Sherbrooke Est',
            drododiscr: 'Principale',
            drodotopos: 'O',
            gaparite: 'I',
            drparite: 'P',
            gaminadr: 1001,
            gaminsuf: 'A',
            gamaxadr: 1999,
            gamaxsuf: 'C',
            drminadr: 1000,
            drminsuf: 'B',
            drmaxadr: 1998,
            drmaxsuf: 'D',
            geog: sampleLineString,
        };

        expect(dbRecord).toBeDefined();
        expect(dbRecord.ogc_fid).toBe(123);
        expect(dbRecord.idrte).toBe('RTQ2500000123');
        expect(dbRecord.geog?.coordinates.length).toBe(3);
    });

    // Test the geog as text db record type
    test('DbAdressesQuebecRouteRecordGeogAsText can be created with valid data', () => {
        const dbRecord: DbAdressesQuebecRouteRecordGeogAsText = {
            ogc_fid: 123,
            idrte: 'RTQ2500000123',
            version: '2023-01-15',
            norte: 132,
            clsrte: 'Autoroute',
            clsfnction: 'National',
            caractrte: 'Pavée',
            gamunnom: 'Montréal',
            drmunnom: 'Longueuil',
            gaarrnom: 'Mercier-Hochelaga-Maisonneuve',
            drarrnom: 'Nom à droite',
            gaodogener: 'Rue',
            gaodoparti: 'de',
            gaodospeci: 'Sherbrooke',
            gaodoorien: 'Est',
            gaodoreclg: 'Rue de Sherbrooke Est',
            gaododiscr: 'Principale',
            gaodotopos: 'O',
            drodogener: 'Rue',
            drodoparti: 'de',
            drodospeci: 'Sherbrooke',
            drodoorien: 'Est',
            drodoreclg: 'Rue Sherbrooke Est',
            drododiscr: 'Principale',
            drodotopos: 'O',
            gaparite: 'I',
            drparite: 'P',
            gaminadr: 1001,
            gaminsuf: 'A',
            gamaxadr: 1999,
            gamaxsuf: 'C',
            drminadr: 1000,
            drminsuf: 'B',
            drmaxadr: 1998,
            drmaxsuf: 'D',
            geog: 'LINESTRING(-73.5456 45.5088, -73.5432 45.5076, -73.5401 45.506)',
        };

        expect(dbRecord).toBeDefined();
        expect(dbRecord.ogc_fid).toBe(123);
        expect(dbRecord.idrte).toBe('RTQ2500000123');
        expect(dbRecord.geog).toContain('LINESTRING');
    });
});
