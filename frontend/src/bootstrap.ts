import axios from 'axios';
import { API_ROOT } from '@/config/api';

axios.defaults.headers.common['X-Requested-With'] = 'XMLHttpRequest';
axios.defaults.withCredentials = true;
axios.defaults.baseURL = API_ROOT;
