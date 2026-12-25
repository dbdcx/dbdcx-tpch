// The functions in Hyper: SQL on the hyperdb-wasm of the SDK, which installs the extension like an application does.

export default ({ sql, assertEqual }) => {
    describe('dbgen in Hyper', () => {
        it('generates every row in parallel', async () => {
            const { rows } = await sql('SELECT count(*), min(l_shipdate)::text FROM tpch_lineitem(0.01)');
            assertEqual(rows, [['60175', '1992-01-04']], 'the line items');
        });

        it('generates tables that join', async () => {
            const { rows } = await sql(`
                SELECT r_name, count(*)
                FROM tpch_nation(1) JOIN tpch_region(1) ON n_regionkey = r_regionkey
                GROUP BY r_name
                ORDER BY r_name`);
            const regions = ['AFRICA', 'AMERICA', 'ASIA', 'EUROPE', 'MIDDLE EAST'];
            assertEqual(rows.map(([name, count]) => [name.trim(), count]), regions.map(name => [name, '5']), 'the nations');
        });
    });
};
