import React from 'react';
import { useTranslation } from 'react-i18next';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaInput from '@awesome.me/webawesome/dist/react/input/index.js';

import { request } from '../socket.js';

/** Correction to report (`Report` in rust/backend/src/db/rqrr/reported_differences.rs) */
type Report = { kind: 'removed' | 'geometry' | 'missing'; note: string | null };

/** Kinds of correction of each source, the first one by default; their labels are the `reportToMinistry.kinds`
 * translations */
const KINDS: Record<'rqrr' | 'osm', Report['kind'][]> = {
    rqrr: ['removed', 'geometry'],
    osm: ['missing'],
};

type Props = {
    source: 'rqrr' | 'osm';
    /** Id of the RQRR road segment or of the OSM street */
    id: number;
    /** Called after the segment is reported or no longer reported, to compare again */
    onChange: () => void;
    onError: (message: string) => void;
};

/**
 * Report of a correction of the RQRR, exported to the ministry (see `reported_differences`): a RQRR road
 * segment that no longer exists or whose geometry is to correct (e.g. a street eroded by the shore), or an
 * OSM street missing from the RQRR. A button opens a form with the kind of correction and a note; once
 * reported, the report is shown with a button to delete it.
 * @param props.source Source of the street
 * @param props.id Id of the RQRR road segment or of the OSM street
 * @param props.onChange Called after the change
 * @param props.onError Called with the server error message
 */
const ReportToMinistry = ({ source, id, onChange, onError }: Props): React.JSX.Element | null => {
    const { t } = useTranslation();
    // Saved report, null when none, undefined while loading
    const [report, setReport] = React.useState<Report | null>();
    // Report being entered, undefined when the form is closed
    const [draft, setDraft] = React.useState<Report>();

    React.useEffect(() => {
        setReport(undefined);
        setDraft(undefined);
        // Ignore responses of segments replaced by a newer one
        let current = true;
        request<Report | null>('rqrr.report', { source, id })
            .then((found) => current && setReport(found))
            .catch((e: Error) => onError(e.message));
        return () => {
            current = false;
        };
    }, [source, id, onError]);

    const save = (saved: Report | null) =>
        request<null>('rqrr.setReport', { source, id, report: saved })
            .then(() => {
                setReport(saved);
                setDraft(undefined);
                onChange();
            })
            .catch((e: Error) => onError(e.message));

    if (report) {
        return (
            <p>
                {t('reportToMinistry.reported', {
                    kind: t(`reportToMinistry.kinds.${report.kind}`),
                })}
                {report.note && ` (${report.note})`}.{' '}
                <WaButton size="s" appearance="outlined" onClick={() => save(null)}>
                    {t('reportToMinistry.remove')}
                </WaButton>
            </p>
        );
    }
    if (report === undefined) {
        return null;
    }
    if (!draft) {
        return (
            <WaButton
                size="s"
                appearance="outlined"
                onClick={() => setDraft({ kind: KINDS[source][0], note: null })}
            >
                {t(`reportToMinistry.buttons.${source}`)}
            </WaButton>
        );
    }
    return (
        <div className="report-to-ministry">
            <select
                value={draft.kind}
                onChange={(e) => setDraft({ ...draft, kind: e.target.value as Report['kind'] })}
            >
                {KINDS[source].map((kind) => (
                    <option key={kind} value={kind}>
                        {t(`reportToMinistry.kinds.${kind}`)}
                    </option>
                ))}
            </select>
            <WaInput
                size="s"
                placeholder={t('reportToMinistry.note')}
                value={draft.note ?? ''}
                onInput={(e) =>
                    setDraft({ ...draft, note: (e.target as HTMLInputElement).value || null })
                }
            />
            <WaButton size="s" onClick={() => save({ ...draft, note: draft.note?.trim() || null })}>
                {t('reportToMinistry.report')}
            </WaButton>
            <WaButton size="s" appearance="plain" onClick={() => setDraft(undefined)}>
                {t('common.cancel')}
            </WaButton>
        </div>
    );
};

export default ReportToMinistry;
