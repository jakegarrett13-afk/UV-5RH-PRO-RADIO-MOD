/* Candidate PRO application origin from published v1/v2 vectors.
 * A deliberately small image/RAM budget; this does not measure the MCU sizes.
 * The first 4 KiB (stock update loader) is outside this linker allocation.
 */
MEMORY
{
  FLASH : ORIGIN = 0x08001000, LENGTH = 28K
  RAM   : ORIGIN = 0x20000000, LENGTH = 16K
}
