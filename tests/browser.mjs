// The table functions in a browser: the extension runs on the browser test host of the SDK, each instance in a Web Worker.

export default ({ run, assert, assertEqual }) => {
    const dbgen = (table, ...args) => run({ name: `tpch_${table}`, arguments: args });

    describe('dbgen', () => {
        it('generates a small table', async () => {
            const result = await dbgen('region', 1);
            assertEqual(result.columns, ['r_regionkey', 'r_name', 'r_comment'], 'the columns');
            const names = result.rows.map(([key, name]) => [Number(key), name]);
            const regions = ['AFRICA', 'AMERICA', 'ASIA', 'EUROPE', 'MIDDLE EAST'];
            assertEqual(names, regions.map((name, key) => [key, name]), 'the regions');
        });

        it('generates the rows of dbgen', async () => {
            const { columns, rows } = await dbgen('lineitem', 0.01);
            assert(rows.length === 60_175, `${rows.length} rows`);
            const value = (row, name) => row[columns.indexOf(name)];
            const first = rows.find(row => value(row, 'l_orderkey') === '1' && value(row, 'l_linenumber') === '1');
            assertEqual(value(first, 'l_quantity'), '17.00', 'a Numeric');
            assertEqual(value(first, 'l_shipdate'), '1996-03-13', 'a Date');
            assertEqual(value(first, 'l_comment'), 'egular courts above the', 'a comment');
        });

        it('reports errors', async () => {
            const error = await dbgen('lineitem', -1).then(
                () => 'no error',
                e => e.message,
            );
            assert(error.includes('sf is -1'), error);
        });

        it('takes the parts as integers', async () => {
            const first = await dbgen('region', 1, 2, 0);
            assertEqual(first.rows.length, 5, 'step 0 has every region');
            const second = await dbgen('region', 1, 2, 1);
            assertEqual(second.rows.length, 0, 'step 1 has none');
            const error = await dbgen('region', 1, '2', 0).then(
                () => 'no error',
                e => e.message,
            );
            assert(error.includes('children, is Utf8 and not Int32'), error);
        });
    });
};
