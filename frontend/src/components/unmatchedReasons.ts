import i18n from '../i18n.js';
import type { AddressAction } from './AddressDecisionMenu.js';

/**
 * Why a property registry address is not combined
 * @param reason Code of the reason (see `Unmatched` in the api-server)
 * @returns Its text, the code itself when unknown
 */
export const unmatchedReasonText = (reason: string): string =>
    i18n.t(`unmatchedReasons.reasons.${reason}`, { defaultValue: reason });

/** Why a RQA address without property registry address is ignored without a saved decision (`ignoree_auto`, see
 * `is_ignored_automatically` in the api-server) */
export const autoIgnoredReasonText = (): string => i18n.t('unmatchedReasons.autoIgnored');

/**
 * Why an address is to validate again (`a_revalider`): ignored, with the sources which changed since
 * (`sources_modifiees`), else postponed, its source having changed since
 * @param changedSources Sources of the ignored address which changed since, none for a postponed address
 * @returns The text
 */
export const revalidationText = (changedSources: string[] | null | undefined): string =>
    changedSources
        ? i18n.t('unmatchedReasons.ignoredToRevalidate', {
              // Names of the sources which can change (`SOURCES` of `matched_addresses/ignored.rs` in the api-server)
              sources: changedSources
                  .map((source) =>
                      i18n.t(`unmatchedReasons.changedSources.${source}`, { defaultValue: source })
                  )
                  .join(', '),
          })
        : i18n.t('unmatchedReasons.postponedToRevalidate');

/**
 * Decision taken by hand on an address not combined, which is then no longer to validate: its saved decision, else
 * `report` for an address only reported to the RQA or the MAMH, none without any
 * @param properties Properties of the address: its `decision`, and whether it is reported to the RQA (`signalee`) or
 * the MAMH (`signalee_mamh`)
 * @returns The decision, null without any
 */
export const unmatchedDecision = (
    properties: { [name: string]: unknown } | null | undefined
): AddressAction | null => {
    if (properties?.decision) {
        return properties.decision as AddressAction;
    }
    return properties?.signalee === true || properties?.signalee_mamh === true ? 'report' : null;
};
