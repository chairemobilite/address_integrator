import wkx from 'wkx';
import {
    AdressesQuebecRouteRecord,
    DbAdressesQuebecRouteRecordGeogAsText,
    DbAdressesQuebecRouteRecordGeogAsLineString,
} from 'shared/src/types/adressesQuebecRoutes.js';

/**
 * Maps a database record to an application record
 * @param dbRecord The database record from Adresses Quebec Routes
 * @returns The application record with more explicit field names
 */
export function fromDbAsLineString(
    dbRecord: DbAdressesQuebecRouteRecordGeogAsLineString
): AdressesQuebecRouteRecord {
    return {
        id: dbRecord.ogc_fid,
        idRoute: dbRecord.idrte,
        lastUpdate: dbRecord.version,
        roadRef: dbRecord.norte,
        roadClass: dbRecord.clsrte,
        roadClassMTQ: dbRecord.clsfnction,
        roadCaracteristic: dbRecord.caractrte,
        municipalityNameLeft: dbRecord.gamunnom,
        municipalityNameRight: dbRecord.drmunnom,
        boroughNameLeft: dbRecord.gaarrnom,
        boroughNameRight: dbRecord.drarrnom,
        streetNameTypeLeft: dbRecord.gaodogener,
        streetNameLinkLeft: dbRecord.gaodoparti,
        streetNameSpecificLeft: dbRecord.gaodospeci,
        streetNameOrientationLeft: dbRecord.gaodoorien,
        streetNameComposedLeft: dbRecord.gaodoreclg,
        streetNameDiscriminantLeft: dbRecord.gaododiscr,
        streetNameOfficializedLeft: dbRecord.gaodotopos,
        streetNameTypeRight: dbRecord.drodogener,
        streetNameLinkRight: dbRecord.drodoparti,
        streetNameSpecificRight: dbRecord.drodospeci,
        streetNameOrientationRight: dbRecord.drodoorien,
        streetNameComposedRight: dbRecord.drodoreclg,
        streetNameDiscriminantRight: dbRecord.drododiscr,
        streetNameOfficializedRight: dbRecord.drodotopos,
        streetNameCivicOddEvenLeft: dbRecord.gaparite,
        streetNameCivicOddEvenRight: dbRecord.drparite,
        streetNameCivicNumberMinLeft: dbRecord.gaminadr,
        streetNameCivicNumberSuffixMinLeft: dbRecord.gaminsuf,
        streetNameCivicNumberMaxLeft: dbRecord.gamaxadr,
        streetNameCivicNumberSuffixMaxLeft: dbRecord.gamaxsuf,
        streetNameCivicNumberMinRight: dbRecord.drminadr,
        streetNameCivicNumberSuffixMinRight: dbRecord.drminsuf,
        streetNameCivicNumberMaxRight: dbRecord.drmaxadr,
        streetNameCivicNumberSuffixMaxRight: dbRecord.drmaxsuf,
        owner: dbRecord.gestion,
        source: dbRecord.producteur,
        productId: dbRecord.idproduct,
        quality: dbRecord.qualif,
        geog: (dbRecord as DbAdressesQuebecRouteRecordGeogAsLineString).geog,
    };
}

/**
 * Maps an application record to a database record
 * @param record The application record with explicit field names
 * @returns The database record for Adresses Quebec Routes
 */
export function toDbAsLineString(
    record: AdressesQuebecRouteRecord
): DbAdressesQuebecRouteRecordGeogAsLineString {
    return {
        ogc_fid: record.id,
        idrte: record.idRoute,
        version: record.lastUpdate,
        norte: record.roadRef,
        clsrte: record.roadClass,
        clsfnction: record.roadClassMTQ,
        caractrte: record.roadCaracteristic,
        gamunnom: record.municipalityNameLeft,
        drmunnom: record.municipalityNameRight,
        gaarrnom: record.boroughNameLeft,
        drarrnom: record.boroughNameRight,
        gaodogener: record.streetNameTypeLeft,
        gaodoparti: record.streetNameLinkLeft,
        gaodospeci: record.streetNameSpecificLeft,
        gaodoorien: record.streetNameOrientationLeft,
        gaodoreclg: record.streetNameComposedLeft,
        gaododiscr: record.streetNameDiscriminantLeft,
        gaodotopos: record.streetNameOfficializedLeft,
        drodogener: record.streetNameTypeRight,
        drodoparti: record.streetNameLinkRight,
        drodospeci: record.streetNameSpecificRight,
        drodoorien: record.streetNameOrientationRight,
        drodoreclg: record.streetNameComposedRight,
        drododiscr: record.streetNameDiscriminantRight,
        drodotopos: record.streetNameOfficializedRight,
        gaparite: record.streetNameCivicOddEvenLeft,
        drparite: record.streetNameCivicOddEvenRight,
        gaminadr: record.streetNameCivicNumberMinLeft,
        gaminsuf: record.streetNameCivicNumberSuffixMinLeft,
        gamaxadr: record.streetNameCivicNumberMaxLeft,
        gamaxsuf: record.streetNameCivicNumberSuffixMaxLeft,
        drminadr: record.streetNameCivicNumberMinRight,
        drminsuf: record.streetNameCivicNumberSuffixMinRight,
        drmaxadr: record.streetNameCivicNumberMaxRight,
        drmaxsuf: record.streetNameCivicNumberSuffixMaxRight,
        gestion: record.owner,
        producteur: record.source,
        idproduct: record.productId,
        qualif: record.quality,
        geog: record.geog,
    };
}

/**
 * Converts a AdressesQuebecRouteRecord to a DbAdressesQuebecRouteRecordGeogAsText
 * @param record The AdressesQuebecRouteRecord to convert
 * @returns A DbAdressesQuebecRouteRecordGeogAsText object
 */
export const toDbAsText = (
    record: AdressesQuebecRouteRecord
): DbAdressesQuebecRouteRecordGeogAsText => {
    const dbRecord: DbAdressesQuebecRouteRecordGeogAsLineString = toDbAsLineString(record);
    return {
        ...dbRecord,
        geog: record.geog
            ? wkx.Geometry.parseGeoJSON(record.geog).toWkb().toString('hex')
            : undefined,
    } as DbAdressesQuebecRouteRecordGeogAsText;
};
