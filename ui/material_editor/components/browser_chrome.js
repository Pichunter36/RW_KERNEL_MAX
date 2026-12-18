/** Shared browser geometry: search, optional sort/filter, then view modes. */
import {el} from './property_controls.js';
export function browserSearchRow(search,...controls){
 const row=el('div','rw-browser-search-row');search.classList.add('rw-browser-search-input');if(!search.getAttribute('aria-label')&&!search.getAttribute('aria-labelledby'))search.setAttribute('aria-label',search.placeholder||'Search resources');row.append(search,...controls);return row;
}
