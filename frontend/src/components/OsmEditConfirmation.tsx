import React from 'react';
import { useTranslation } from 'react-i18next';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';

/** Edit of the list, e.g. the tags to add to an OSM element */
export type OsmEdit = {
    id: string;
    /** Text of the checkbox */
    label: string;
    /** Path of its element on the OSM website, e.g. `node/12`, none for an element to add */
    osmPath?: string;
};

type Props = {
    /** Edits to list, each with a checkbox */
    edits: OsmEdit[];
    /** Ids of the checked edits */
    checkedIds: ReadonlySet<string>;
    onCheck: (checkedIds: ReadonlySet<string>) => void;
    /** Text instead of the list, e.g. without any edit or with too many of them */
    summary?: string;
    /** Text of the button sending the edits */
    saveLabel: string;
    /** OSM page where the user authorizes the edits, null once authorized */
    authorizationUrl: string | null;
    isWorking: boolean;
    onSave: () => void;
    onCancel: () => void;
    /** Shown below the list, e.g. the number of addresses left out */
    children?: React.ReactNode;
};

/** Link to an element or changeset on the OSM website */
export const OsmLink = ({ path }: { path: string }): React.JSX.Element => (
    <a href={`https://www.openstreetmap.org/${path}`} target="_blank" rel="noreferrer">
        {path}
    </a>
);

/**
 * Confirmation of edits before they are sent to OSM: the edits, each with a checkbox and one for all of them, or a
 * text instead, then the buttons sending the checked ones and cancelling. Until the user authorized the OSM edits, a
 * link to the OSM page authorizing them is shown instead of the button sending them.
 */
const OsmEditConfirmation = ({
    edits,
    checkedIds,
    onCheck,
    summary,
    saveLabel,
    authorizationUrl,
    isWorking,
    onSave,
    onCancel,
    children,
}: Props): React.JSX.Element => {
    const { t } = useTranslation();
    const toggle = (id: string, isChecked: boolean) => {
        const checked = new Set(checkedIds);
        if (isChecked) {
            checked.add(id);
        } else {
            checked.delete(id);
        }
        onCheck(checked);
    };
    return (
        <section>
            {summary !== undefined ? (
                <p>{summary}</p>
            ) : (
                <>
                    <label style={{ display: 'block' }}>
                        <input
                            type="checkbox"
                            checked={checkedIds.size === edits.length}
                            ref={(input) => {
                                if (input) {
                                    input.indeterminate =
                                        checkedIds.size > 0 && checkedIds.size < edits.length;
                                }
                            }}
                            onChange={(e) =>
                                onCheck(new Set(e.target.checked ? edits.map(({ id }) => id) : []))
                            }
                        />{' '}
                        <strong>
                            {t('osmMissingAddressTags.checkAll', {
                                checked: checkedIds.size,
                                total: edits.length,
                            })}
                        </strong>
                    </label>
                    <div style={{ maxHeight: '20em', overflowY: 'auto' }}>
                        {edits.map(({ id, label, osmPath }) => (
                            <div key={id}>
                                <label>
                                    <input
                                        type="checkbox"
                                        checked={checkedIds.has(id)}
                                        onChange={(e) => toggle(id, e.target.checked)}
                                    />{' '}
                                    {label}
                                </label>{' '}
                                {osmPath && <OsmLink path={osmPath} />}
                            </div>
                        ))}
                    </div>
                </>
            )}
            {children}
            {authorizationUrl !== null && (
                <p>
                    <a href={authorizationUrl} target="_blank" rel="noreferrer">
                        {t('osmMissingAddressTags.authorize')}
                    </a>{' '}
                    {t('osmMissingAddressTags.authorizeThenList')}
                </p>
            )}
            <p>
                {authorizationUrl === null && edits.length > 0 && (
                    <WaButton
                        size="s"
                        variant="brand"
                        disabled={isWorking || checkedIds.size === 0}
                        onClick={onSave}
                    >
                        {saveLabel}
                    </WaButton>
                )}{' '}
                <WaButton size="s" appearance="outlined" disabled={isWorking} onClick={onCancel}>
                    {t('osmMissingAddressTags.cancel')}
                </WaButton>
            </p>
        </section>
    );
};

export default OsmEditConfirmation;
