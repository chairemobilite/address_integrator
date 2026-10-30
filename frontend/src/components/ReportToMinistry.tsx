import React from 'react';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaInput from '@awesome.me/webawesome/dist/react/input/index.js';

import { request } from '../socket.js';

/** Correction to report (`Report` in rust/backend/src/db/rqrr/reported_differences.rs) */
type Report = { kind: 'removed' | 'geometry' | 'missing'; note: string | null };

/** Labels of the kinds of correction of each source, the first one by default */
const KINDS: Record<'rqrr' | 'osm', Partial<Record<Report['kind'], string>>> = {
    rqrr: {
        removed: 'Tronçon inexistant',
        geometry: 'Géométrie à corriger (en partie disparu ou mal placé)',
    },
    osm: { missing: 'Tronçon manquant dans le RQRR' },
};

/** Text of the button opening the form, by source */
const REPORT_BUTTON = {
    rqrr: 'Signaler ce tronçon au MTMD',
    osm: 'Signaler au MTMD : tronçon manquant dans le RQRR',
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
                Signalé au MTMD : {KINDS[source][report.kind]}
                {report.note && ` (${report.note})`}.{' '}
                <WaButton size="s" appearance="outlined" onClick={() => save(null)}>
                    Retirer le signalement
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
                onClick={() =>
                    setDraft({ kind: Object.keys(KINDS[source])[0] as Report['kind'], note: null })
                }
            >
                {REPORT_BUTTON[source]}
            </WaButton>
        );
    }
    return (
        <div className="report-to-ministry">
            <select
                value={draft.kind}
                onChange={(e) => setDraft({ ...draft, kind: e.target.value as Report['kind'] })}
            >
                {Object.entries(KINDS[source]).map(([kind, label]) => (
                    <option key={kind} value={kind}>
                        {label}
                    </option>
                ))}
            </select>
            <WaInput
                size="s"
                placeholder="Note, ex. bout de rue érodé par le littoral"
                value={draft.note ?? ''}
                onInput={(e) =>
                    setDraft({ ...draft, note: (e.target as HTMLInputElement).value || null })
                }
            />
            <WaButton size="s" onClick={() => save({ ...draft, note: draft.note?.trim() || null })}>
                Signaler
            </WaButton>
            <WaButton size="s" appearance="plain" onClick={() => setDraft(undefined)}>
                Annuler
            </WaButton>
        </div>
    );
};

export default ReportToMinistry;
