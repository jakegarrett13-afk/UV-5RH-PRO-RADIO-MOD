/* V2 loader excluded. Conservative 16 KiB RAM; published PRO images use more. */
MEMORY {
 FLASH : ORIGIN = 0x08001000, LENGTH = 124K
 RAM : ORIGIN = 0x20000000, LENGTH = 16K
}
