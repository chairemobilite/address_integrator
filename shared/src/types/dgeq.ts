/**
 * TypeScript type definitions for DGEQ (Directeur général des élections du Québec) data
 */

/**
 * Municipality CSV Record (LP1E01_MUNCP)
 */
export type MunicipalityCsvRecord = {
    NO_SEQNC_MUNCP: number;
    NM_MUNCP: string;
    NM_TRI_MUNCP: string;
    CO_MUNCP: string;
    CO_DESGN_MUNCP?: string;
    CO_STAT_MUNCP?: string;
    CO_REGN_ADMNS?: string;
    NO_REFRN_MUNCP?: string;
    LEPMUNRC_ID?: string;
};

/**
 * Odonym CSV Record (LP1E02_ODONM)
 */
export type OdonymCsvRecord = {
    NO_SEQNC_ODONM: number;
    NO_SEQNC_MUNCP: number;
    NM_SPECF_ODONM: string;
    NM_TRI_ODONM: string;
    CO_GENRQ_ODONM?: string;
    CO_FORMT_GENRQ?: string;
    CO_INDIC_OFFCL?: string;
    CO_TYPE_ODONM?: string;
    CO_PARTC_LIASN?: string;
    CO_DIRCT?: string;
    NO_REFRN_ODONM?: string;
    RECOMP_INDEX_ODO?: string;
    RECOMP_NORML_ODO?: string;
    RECOMP_POSTL_ODO?: string;
};

/**
 * Address CSV Record (LP1E03_NO_CIVQ)
 */
export type AddressCsvRecord = {
    NO_SEQNC_NO_CIVQ: number;
    NO_SEQNC_ODONM: number;
    CO_POSTL?: string;
    NO_CIVQ: string;
    NO_CIVQ_SUFFX?: string;
    NO_APPRT?: string;
    NO_APPRT_SUFFX?: string;
    CO_CATGR_ADRS?: string;
    CO_INDIC_ADRS_VALD?: string;
};

/**
 * Element Code CSV Record (PI2E03_ELEMN_CODE)
 */
export type ElementCodeCsvRecord = {
    NM_ORGAN_ELEMN_CODE: string;
    DE_ELEMN_CODE: string;
    LG_MAXMM_ELEMN_CODE?: number;
    LG_MAXMM_DESCR?: number;
};

/**
 * Odonym Component CSV Record (PI2E05_COMPS_ODONM)
 */
export type OdonymComponentCsvRecord = {
    CO_GENRQ_ODONM: string;
    CO_FORMT_GENRQ: string;
    NM_GENRQ: string;
    CO_INDIC_IMPRS_ODONM?: string;
    DE_COMPS_DESGN?: string;
    DE_COMPS_DE?: string;
    DE_COMPS_A?: string;
    CO_INDIC_VOIE?: string;
    NM_ABRVT_POSTL?: string;
    CO_LANG?: string;
};

/**
 * Element Code Value CSV Record (PI2E06_VALR_ELEMN_CODE)
 */
export type ElementCodeValueCsvRecord = {
    NM_ORGAN_ELEMN_CODE: string;
    VA_ELEMN_CODE: string;
    CO_INDIC_ACTIF?: string;
    DE_VALR_CODE: string;
};

/**
 * Postal Code CSV Record (PI2E08_CODE_POSTL)
 */
export type PostalCodeCsvRecord = {
    NO_SEQNC_CODE_POSTL: number;
    CO_POSTL: string;
    NO_SEQNC_MUNCP: number;
    NO_SEQNC_POSTL?: number;
    NO_SEQNC_ODONM?: number;
    NM_MUNCP?: string;
    NM_TRI_MUNCP?: string;
    CO_DESGN_MUNCP?: string;
    NM_SPECF_ODONM?: string;
    NM_TRI_ODONM?: string;
    CO_GENRQ_ODONM?: string;
    CO_PARTC_LIASN?: string;
    CO_DIRCT?: string;
    NM_MUNCP_POSTE_CAND?: string;
};

/**
 * MRC CSV Record
 */
export type MrcCsvRecord = {
    ID_MRC: number;
    NOM: string;
    NOM_TRI: string;
    CODE: number;
    CODE_CATEGORIE?: string;
};

/**
 * Administrative Region CSV Record
 */
export type AdministrativeRegionCsvRecord = {
    ID_RA: number;
    CODE: string;
    NOM: string;
    NOM_TRI: string;
};
