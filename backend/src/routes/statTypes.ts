export type StatField = {
    fieldName: string;
    title: string;
    xLabel: string;
    yLabel?: string;
    whereClause?: string;
    sortByCount?: boolean;
};

export type StatsResult = {
    data: any;
    svg: string;
    total?: number;
};
