import express from 'express';
import cors from 'cors';
import propertyRegistryRoutes from './routes/propertyRegistry.routes.js';
import osmRoutes from './routes/osm.routes.js';
import http from 'http';
import yargs from 'yargs';
import { hideBin } from 'yargs/helpers';

// Parse command line arguments synchronously
const argv = yargs(hideBin(process.argv))
    .option('port', {
        alias: 'p',
        description: 'Port to run the server on',
        type: 'number',
    })
    .help()
    .parseSync(); // Use parseSync instead of argv

const app = express();
// Priority: command line arg > environment variable > default value
const port = argv.port || process.env.SERVER_PORT || 3001;

app.use(cors() as unknown as express.RequestHandler);
app.use(express.json() as unknown as express.RequestHandler);
app.use(express.static('../client/www') as unknown as express.RequestHandler);

http.createServer(app);

// Health check
app.get('/api/health', (req, res) => {
    res.json({ status: 'OK' });
});

// Routes
app.use('/api/propertyRegistry', propertyRegistryRoutes);
app.use('/api/osm', osmRoutes);

// Serve index.html for all other routes
app.get('*', (req, res) => {
    res.sendFile('index.html', { root: '../client/www' });
});

app.listen(port, () => {
    /* eslint-disable no-console */
    console.log(`Server running at http://localhost:${port}`);
    /* eslint-enable no-console */
});
