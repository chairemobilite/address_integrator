import React from 'react';
import WaDetails from '@awesome.me/webawesome/dist/react/details/index.js';

type Props = {
    summary: React.ReactNode;
    /** `[column, value]` pairs, in the table column order */
    attributes: [string, unknown][];
    /** Open when shown, true by default */
    open?: boolean;
};

/** Collapsible table of the attributes of a database row, open by default */
const AttributesTable: React.FC<Props> = ({ summary, attributes, open = true }) => (
    <WaDetails open={open}>
        <span slot="summary">{summary}</span>
        <table className="attributes">
            <tbody>
                {attributes.map(([column, value]) => (
                    <tr key={column}>
                        <th>{column}</th>
                        <td>{value === null ? '' : String(value)}</td>
                    </tr>
                ))}
            </tbody>
        </table>
    </WaDetails>
);

export default AttributesTable;
