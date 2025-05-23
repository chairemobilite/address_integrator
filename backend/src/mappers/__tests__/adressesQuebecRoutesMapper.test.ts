import { describe, test, expect, vi, beforeEach } from 'vitest';
import wkx from 'wkx';
import { fromDbAsLineString, toDbAsLineString, toDbAsText } from '../adressesQuebecRoutesMapper.js';
import {
    AdressesQuebecRouteRecord,
    DbAdressesQuebecRouteRecordGeogAsLineString,
    DbAdressesQuebecRouteRecordGeogAsText,
} from 'shared/src/types/adressesQuebecRoutes.js';

// Mock wkx
vi.mock('wkx', () => {
    const mockToWkb = vi.fn().mockReturnValue({
        toString: vi
            .fn()
            .mockReturnValue(
                '0102000020E61000000300000000000000008067C0AE47E11A41000000000080544014AE47E17A8067C066666666668054401F85EB51388067C0E17A14AE478054C0'
            ), // linestring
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

describe('adressesQuebecRoutesMapper', () => {
    beforeEach(() => {
        vi.clearAllMocks();
    });

    // Sample data for tests
    const sampleLineString: GeoJSON.LineString = {
        type: 'LineString',
        coordinates: [
            [-73.5456, 45.5088],
            [-73.5432, 45.5076],
            [-73.5401, 45.506],
        ],
    };

    const testRecord: AdressesQuebecRouteRecord = {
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
        drarrnom: 'Mercier-Hochelaga-Maisonneuve',
        gaodogener: 'Rue',
        gaodoparti: 'de',
        gaodospeci: 'Sherbrooke',
        gaodoorien: 'Est',
        gaodoreclg: 'Rue de Sherbrooke Est',
        gaododiscr: 'Principale',
        gaodotopos: 'O',
        drodogener: 'Rue',
        drodoparti: 'Rue',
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
        geog: sampleLineString,
    };

    test('toDbAsLineString converts camelCase to snake_case', () => {
        const result = toDbAsLineString(testRecord);

        expect(result.ogc_fid).toBe(testRecord.id);
        expect(result.idrte).toBe(testRecord.idRoute);
        expect(result.version).toBe(testRecord.lastUpdate);
        expect(result.norte).toBe(testRecord.roadRef);
        expect(result.clsrte).toBe(testRecord.roadClass);
        expect(result.clsfnction).toBe(testRecord.roadClassMTQ);
        expect(result.caractrte).toBe(testRecord.roadCaracteristic);
        expect(result.gamunnom).toBe(testRecord.municipalityNameLeft);
        expect(result.drmunnom).toBe(testRecord.municipalityNameRight);
        expect(result.gaarrnom).toBe(testRecord.boroughNameLeft);
        expect(result.drarrnom).toBe(testRecord.boroughNameRight);
        expect(result.gaodogener).toBe(testRecord.streetNameTypeLeft);
        expect(result.gaodoparti).toBe(testRecord.streetNameLinkLeft);
        expect(result.gaodospeci).toBe(testRecord.streetNameSpecificLeft);
        expect(result.gaodoorien).toBe(testRecord.streetNameOrientationLeft);
        expect(result.gaodoreclg).toBe(testRecord.streetNameComposedLeft);
        expect(result.gaododiscr).toBe(testRecord.streetNameDiscriminantLeft);
        expect(result.gaodotopos).toBe(testRecord.streetNameOfficializedLeft);
        expect(result.drodogener).toBe(testRecord.streetNameTypeRight);
        expect(result.drodoparti).toBe(testRecord.streetNameLinkRight);
        expect(result.drodospeci).toBe(testRecord.streetNameSpecificRight);
        expect(result.drodoorien).toBe(testRecord.streetNameOrientationRight);
        expect(result.drodoreclg).toBe(testRecord.streetNameComposedRight);
        expect(result.drododiscr).toBe(testRecord.streetNameDiscriminantRight);
        expect(result.drodotopos).toBe(testRecord.streetNameOfficializedRight);
        expect(result.gaparite).toBe(testRecord.streetNameCivicOddEvenLeft);
        expect(result.drparite).toBe(testRecord.streetNameCivicOddEvenRight);
        expect(result.gaminadr).toBe(testRecord.streetNameCivicNumberMinLeft);
        expect(result.gaminsuf).toBe(testRecord.streetNameCivicNumberSuffixMinLeft);
        expect(result.gamaxadr).toBe(testRecord.streetNameCivicNumberMaxLeft);
        expect(result.gamaxsuf).toBe(testRecord.streetNameCivicNumberSuffixMaxLeft);
        expect(result.drminadr).toBe(testRecord.streetNameCivicNumberMinRight);
        expect(result.drminsuf).toBe(testRecord.streetNameCivicNumberSuffixMinRight);
        expect(result.drmaxadr).toBe(testRecord.streetNameCivicNumberMaxRight);
        expect(result.drmaxsuf).toBe(testRecord.streetNameCivicNumberSuffixMaxRight);
        expect(result.gestion).toBe(testRecord.owner);
        expect(result.producteur).toBe(testRecord.source);
        expect(result.idproduct).toBe(testRecord.productId);
        expect(result.qualif).toBe(testRecord.quality);
        expect(result.geog).toEqual(testRecord.geog);
    });

    test('fromDbAsLineString converts snake_case to camelCase', () => {
        const result = fromDbAsLineString(dbRecord);

        expect(result.id).toBe(dbRecord.ogc_fid);
        expect(result.idRoute).toBe(dbRecord.idrte);
        expect(result.lastUpdate).toBe(dbRecord.version);
        expect(result.roadRef).toBe(dbRecord.norte);
        expect(result.roadClass).toBe(dbRecord.clsrte);
        expect(result.roadClassMTQ).toBe(dbRecord.clsfnction);
        expect(result.roadCaracteristic).toBe(dbRecord.caractrte);
        expect(result.municipalityNameLeft).toBe(dbRecord.gamunnom);
        expect(result.municipalityNameRight).toBe(dbRecord.drmunnom);
        expect(result.boroughNameLeft).toBe(dbRecord.gaarrnom);
        expect(result.boroughNameRight).toBe(dbRecord.drarrnom);
        expect(result.streetNameTypeLeft).toBe(dbRecord.gaodogener);
        expect(result.streetNameLinkLeft).toBe(dbRecord.gaodoparti);
        expect(result.streetNameSpecificLeft).toBe(dbRecord.gaodospeci);
        expect(result.streetNameOrientationLeft).toBe(dbRecord.gaodoorien);
        expect(result.streetNameComposedLeft).toBe(dbRecord.gaodoreclg);
        expect(result.streetNameDiscriminantLeft).toBe(dbRecord.gaododiscr);
        expect(result.streetNameOfficializedLeft).toBe(dbRecord.gaodotopos);
        expect(result.streetNameTypeRight).toBe(dbRecord.drodogener);
        expect(result.streetNameLinkRight).toBe(dbRecord.drodoparti);
        expect(result.streetNameSpecificRight).toBe(dbRecord.drodospeci);
        expect(result.streetNameOrientationRight).toBe(dbRecord.drodoorien);
        expect(result.streetNameComposedRight).toBe(dbRecord.drodoreclg);
        expect(result.streetNameDiscriminantRight).toBe(dbRecord.drododiscr);
        expect(result.streetNameOfficializedRight).toBe(dbRecord.drodotopos);
        expect(result.streetNameCivicOddEvenLeft).toBe(dbRecord.gaparite);
        expect(result.streetNameCivicOddEvenRight).toBe(dbRecord.drparite);
        expect(result.streetNameCivicNumberMinLeft).toBe(dbRecord.gaminadr);
        expect(result.streetNameCivicNumberSuffixMinLeft).toBe(dbRecord.gaminsuf);
        expect(result.streetNameCivicNumberMaxLeft).toBe(dbRecord.gamaxadr);
        expect(result.streetNameCivicNumberSuffixMaxLeft).toBe(dbRecord.gamaxsuf);
        expect(result.streetNameCivicNumberMinRight).toBe(dbRecord.drminadr);
        expect(result.streetNameCivicNumberSuffixMinRight).toBe(dbRecord.drminsuf);
        expect(result.streetNameCivicNumberMaxRight).toBe(dbRecord.drmaxadr);
        expect(result.streetNameCivicNumberSuffixMaxRight).toBe(dbRecord.drmaxsuf);
        expect(result.owner).toBe(dbRecord.gestion);
        expect(result.source).toBe(dbRecord.producteur);
        expect(result.productId).toBe(dbRecord.idproduct);
        expect(result.quality).toBe(dbRecord.qualif);
        expect(result.geog).toEqual(dbRecord.geog);
    });

    test('toDbAsText converts geog to WKB hex', () => {
        const result = toDbAsText(testRecord) as DbAdressesQuebecRouteRecordGeogAsText;

        expect(result.ogc_fid).toBe(testRecord.id);
        expect(result.idrte).toBe(testRecord.idRoute);
        expect(wkx.Geometry.parseGeoJSON).toHaveBeenCalledWith(testRecord.geog);
        expect(result.geog).toBe(
            '0102000020E61000000300000000000000008067C0AE47E11A41000000000080544014AE47E17A8067C066666666668054401F85EB51388067C0E17A14AE478054C0'
        );
    });

    test('toDbAsText handles undefined geog', () => {
        const recordWithoutGeog = { ...testRecord, geog: undefined };
        const result = toDbAsText(recordWithoutGeog);

        expect(result.geog).toBeUndefined();
        expect(wkx.Geometry.parseGeoJSON).not.toHaveBeenCalled();
    });

    test('Round trip conversion preserves data', () => {
        const dbConverted = toDbAsLineString(testRecord);
        const recordRoundTrip = fromDbAsLineString(dbConverted);

        // Check a few key properties to ensure data is preserved
        expect(recordRoundTrip.id).toBe(testRecord.id);
        expect(recordRoundTrip.idRoute).toBe(testRecord.idRoute);
        expect(recordRoundTrip.lastUpdate).toBe(testRecord.lastUpdate);
        expect(recordRoundTrip.roadClass).toBe(testRecord.roadClass);
        expect(recordRoundTrip.geog).toEqual(testRecord.geog);
    });
});
