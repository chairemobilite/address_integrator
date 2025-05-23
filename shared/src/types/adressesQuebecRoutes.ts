/**
 * Type definitions for Adresses Quebec Routes data
 */

export type AdressesQuebecRouteRecord = {
    id: number;

    idRoute: string;
    lastUpdate?: string;
    roadRef?: number;
    roadClass?: string;
    roadClassMTQ?: string;
    roadCaracteristic?: string;
    municipalityNameLeft?: string;
    municipalityNameRight?: string;
    boroughNameLeft?: string;
    boroughNameRight?: string;
    streetNameTypeLeft?: string;
    streetNameLinkLeft?: string;
    streetNameSpecificLeft?: string;
    streetNameOrientationLeft?: string;
    streetNameComposedLeft?: string;
    streetNameDiscriminantLeft?: string;
    streetNameOfficializedLeft?: string;
    streetNameTypeRight?: string;
    streetNameLinkRight?: string;
    streetNameSpecificRight?: string;
    streetNameOrientationRight?: string;
    streetNameComposedRight?: string;
    streetNameDiscriminantRight?: string;
    streetNameOfficializedRight?: string;
    streetNameCivicOddEvenLeft?: string;
    streetNameCivicOddEvenRight?: string;
    streetNameCivicNumberMinLeft?: number;
    streetNameCivicNumberSuffixMinLeft?: string;
    streetNameCivicNumberMaxLeft?: number;
    streetNameCivicNumberSuffixMaxLeft?: string;
    streetNameCivicNumberMinRight?: number;
    streetNameCivicNumberSuffixMinRight?: string;
    streetNameCivicNumberMaxRight?: number;
    streetNameCivicNumberSuffixMaxRight?: string;
    owner?: string;
    source?: string;
    productId?: string;
    quality?: string;

    geog?: GeoJSON.LineString;
};

export type DbAdressesQuebecRouteRecord = {
    // exported only for testing, you should use DbAdressesQuebecRouteRecordGeogAsLineString or DbAdressesQuebecRouteRecordGeogAsText
    ogc_fid: number;

    idrte: string;
    version?: string;
    norte?: number;
    clsrte?: string;
    clsfnction?: string;
    caractrte?: string;
    gamunnom?: string;
    drmunnom?: string;
    gaarrnom?: string;
    drarrnom?: string;
    gaodogener?: string;
    gaodoparti?: string;
    gaodospeci?: string;
    gaodoorien?: string;
    gaodoreclg?: string;
    gaododiscr?: string;
    gaodotopos?: string;
    drodogener?: string;
    drodoparti?: string;
    drodospeci?: string;
    drodoorien?: string;
    drodoreclg?: string;
    drododiscr?: string;
    drodotopos?: string;
    gaparite?: string;
    drparite?: string;
    gaminadr?: number;
    gaminsuf?: string;
    gamaxadr?: number;
    gamaxsuf?: string;
    drminadr?: number;
    drminsuf?: string;
    drmaxadr?: number;
    drmaxsuf?: string;
    gestion?: string;
    producteur?: string;
    idproduct?: string;
    qualif?: string;
};

export type DbAdressesQuebecRouteRecordGeogAsLineString = DbAdressesQuebecRouteRecord & {
    geog?: GeoJSON.LineString;
};

export type DbAdressesQuebecRouteRecordGeogAsText = DbAdressesQuebecRouteRecord & {
    geog?: string;
};
