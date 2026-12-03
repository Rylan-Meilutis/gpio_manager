SPI Manager
===========

.. automodule:: gpio_manager.SPIManager
   :members:
   :undoc-members:

Enums
-----
The following enums are used in this class. See the `Enums <enums.html>`_ page for details:

- `SPIMode`
- `SPIBitOrder`
- `SPISlaveSelectPolarity`

SPIManager Class
----------------
The `SPIManager` class provides methods to communicate with SPI devices. Each device is identified by its
`bus` and `slave_select` (chip select) line, so several devices can be open at the same time. Every method
accepts `bus` and `slave_select` keyword arguments, both defaulting to 0.

SPI must be enabled on the Pi (``sudo raspi-config`` > Interface Options > SPI). Bus 0 slave select 0 is
``/dev/spidev0.0`` (BCM GPIO 8 = CE0, 9 = MISO, 10 = MOSI, 11 = SCLK).

Methods
-------
- **Constructor**:
   Initializes the SPIManager class. All instances share the same open devices.

   **Example**::

       spi = gpio_manager.SPIManager()

- **open**:
   Opens an SPI device.

   **Parameters**:

   - `bus` (int): The SPI bus (0-6). **Default**: 0.

   - `slave_select` (int): The slave select line (0-15). **Default**: 0.

   - `clock_speed_hz` (int): The clock speed in Hz. **Default**: 1000000.

   - `mode` (SPIMode): The SPI mode. **Default**: SPIMode.MODE0.

   **Example**::

       spi.open(bus=0, slave_select=0, clock_speed_hz=500_000, mode=gpio_manager.SPIMode.MODE0)

- **close**:
   Closes an SPI device.

   **Example**::

       spi.close(bus=0, slave_select=0)

- **is_open**:
   Returns True if the given device is open.

   **Example**::

       if not spi.is_open():
           spi.open()

- **write**:
   Writes data to the device, ignoring any data received. Returns the number of bytes written.

   **Parameters**:

   - `data` (bytes): The bytes to write.

   **Example**::

       spi.write(b'\x01\x02\x03')

- **read**:
   Reads `length` bytes from the device. A zero byte is sent for every byte read.

   **Parameters**:

   - `length` (int): The number of bytes to read.

   **Returns**:
   - (bytes): The bytes read.

   **Example**::

       data = spi.read(4)

- **transfer**:
   Full-duplex transfer: sends `data` while simultaneously receiving the same number of bytes.

   **Parameters**:

   - `data` (bytes): The bytes to send.

   **Returns**:
   - (bytes): The bytes received.

   **Example**::

       response = spi.transfer(b'\x01\x80\x00')

- **write_read**:
   Writes `write_data` then reads `read_length` bytes, keeping slave select active for the whole transaction.

   **Parameters**:

   - `write_data` (bytes): The bytes to write.

   - `read_length` (int): The number of bytes to read.

   **Returns**:
   - (bytes): The bytes read.

   **Example**::

       data = spi.write_read(b'\x9F', 3)

- **set_clock_speed** / **get_clock_speed**:
   Sets or returns the clock speed in Hz.

   **Example**::

       spi.set_clock_speed(2_000_000)
       print(spi.get_clock_speed())

- **set_mode** / **get_mode**:
   Sets or returns the SPI mode.

   **Example**::

       spi.set_mode(gpio_manager.SPIMode.MODE3)

- **set_bit_order** / **get_bit_order**:
   Sets or returns the bit order. The Raspberry Pi SPI driver only supports `SPIBitOrder.MSB_FIRST`.

- **set_bits_per_word** / **get_bits_per_word**:
   Sets or returns the number of bits per word.

- **set_ss_polarity** / **get_ss_polarity**:
   Sets or returns the slave select polarity.

   **Example**::

       spi.set_ss_polarity(gpio_manager.SPISlaveSelectPolarity.ACTIVE_HIGH)

- **cleanup**:
   Closes all open SPI devices.

   **Example**::

       spi.cleanup()

- **transfer_segments**:
   Performs several segments in one transaction. Slave select stays active between segments unless a segment
   sets `ss_change`. Returns a list with the bytes read for each segment (empty for write-only segments).

   Each `SPISegment` takes:

   - `write_data` (Optional[bytes]): bytes to send.
   - `read_length` (Optional[int]): bytes to read (must equal ``len(write_data)`` when both are set).
   - `clock_speed_hz`, `delay_us`, `bits_per_word` (int): per-segment overrides (0 keeps the device setting).
   - `ss_change` (bool): toggle slave select after this segment.

   **Example**::

       command, response = spi.transfer_segments([
           gpio_manager.SPISegment(write_data=b'\x03\x00\x10'),
           gpio_manager.SPISegment(read_length=16, delay_us=10),
       ])

- **reverse_bits** (static):
   Returns a copy of `data` with the bit order of every byte reversed, for LSB-first devices.

   **Example**::

       spi.write(gpio_manager.SPIManager.reverse_bits(b'\x01'))
