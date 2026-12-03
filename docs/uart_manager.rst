UART Manager
============

.. automodule:: gpio_manager.UARTManager
   :members:
   :undoc-members:

Enums
-----
The following enums are used in this class. See the `Enums <enums.html>`_ page for details:

- `UARTParity`
- `UARTQueue`
- `UARTParityCheck`

UARTManager Class
-----------------
The `UARTManager` class provides methods to communicate over serial ports. Each port is identified by its
device path (e.g. ``"/dev/ttyUSB0"``). Every method accepts a `port` keyword argument; leaving it as ``None``
uses the primary UART on BCM GPIO 14 (TX) and 15 (RX). Several ports can be open at the same time.

To use the GPIO UART, enable the serial port and disable the serial login shell
(``sudo raspi-config`` > Interface Options > Serial Port).

Methods
-------
- **Constructor**:
   Initializes the UARTManager class. All instances share the same open ports.

   **Example**::

       uart = gpio_manager.UARTManager()

- **open**:
   Opens a UART port.

   **Parameters**:

   - `port` (Optional[str]): Device path, or None for the primary UART. **Default**: None.

   - `baud_rate` (int): The line speed. **Default**: 115200.

   - `parity` (UARTParity): The parity mode. **Default**: UARTParity.NONE.

   - `data_bits` (int): Data bits per character (5-8). **Default**: 8.

   - `stop_bits` (int): Stop bits (1 or 2). **Default**: 1.

   **Example**::

       uart.open(baud_rate=9600)
       uart.open(port="/dev/ttyUSB0", baud_rate=115200, parity=gpio_manager.UARTParity.EVEN)

- **close**:
   Closes a UART port.

   **Example**::

       uart.close()
       uart.close(port="/dev/ttyUSB0")

- **is_open**:
   Returns True if the given port is open.

- **write**:
   Writes data, blocking until all of it has been queued for transmission. Returns the number of bytes written.

   **Parameters**:

   - `data` (bytes): The bytes to write.

   **Example**::

       uart.write(b'hello\n')

- **read**:
   Reads up to `length` bytes.

   - `timeout_ms` None (default): blocks until `length` bytes are received.
   - `timeout_ms` 0: returns immediately with whatever data is already waiting.
   - otherwise: returns once `length` bytes are received or the timeout elapses.

   Timeouts have a resolution of 0.1 seconds. Blocking reads can be interrupted with Ctrl+C, and other
   threads can keep writing to the port while a read is waiting.

   **Parameters**:

   - `length` (int): The maximum number of bytes to read.

   - `timeout_ms` (Optional[float]): The timeout in milliseconds. **Default**: None.

   **Returns**:
   - (bytes): The bytes read.

   **Example**::

       data = uart.read(16, timeout_ms=500)

- **read_until**:
   Reads until `terminator` is received (included in the result), `max_length` bytes are received, or
   `timeout_ms` elapses.

   **Parameters**:

   - `terminator` (bytes): **Default**: ``b"\n"``.

   - `max_length` (Optional[int]): **Default**: None (no limit).

   - `timeout_ms` (Optional[float]): **Default**: None (wait forever).

   **Example**::

       line = uart.read_until(b'\r\n', timeout_ms=1000)

- **in_waiting** / **out_waiting**:
   Returns the number of bytes waiting in the input / output queue.

- **drain**:
   Blocks until all queued output has been transmitted.

- **flush**:
   Discards data in the input and/or output queue.

   **Example**::

       uart.flush(gpio_manager.UARTQueue.INPUT)

- **set_baud_rate** / **get_baud_rate**, **set_parity** / **get_parity**, **set_data_bits** / **get_data_bits**, **set_stop_bits** / **get_stop_bits**:
   Change or read the line settings of an open port.

- **set_hardware_flow_control** / **get_hardware_flow_control**:
   Enables, disables, or reads RTS/CTS flow control.

- **set_software_flow_control** / **get_software_flow_control**:
   Enables, disables, or reads XON/XOFF flow control.

- **cleanup**:
   Closes all open UART ports.

- **set_parity_check** / **get_parity_check**:
   Sets or returns how bytes with parity errors are handled (`UARTParityCheck`).

- **get_status**:
   Returns the modem control signals as a dict with the keys `rts`, `cts`, `dtr`, `dsr`, `dcd` and `ri`.

- **set_rts** / **set_dtr**:
   Sets RTS / DTR active (True) or inactive (False). DTR is only available on USB serial adapters.

- **send_stop** / **send_start**:
   Asks the other device to pause / resume transmitting using the enabled flow control
   (XOFF/XON for software flow control, RTS for hardware flow control).
