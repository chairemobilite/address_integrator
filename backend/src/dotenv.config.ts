import { config } from 'dotenv';
import path from 'path';

// Load .env file from the project root
config({ path: path.resolve(import.meta.dirname, '../../.env') });
