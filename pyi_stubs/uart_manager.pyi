from typing import Optional, Dict


class UARTParity:
    """Enum representing the UART parity bit mode."""
    NONE: 'UARTParity'
    """
    No parity bit (Default).
    """
    EVEN: 'UARTParity'
    """
    Even parity.
    """
    ODD: 'UARTParity'
    """
    Odd parity.
    """
    MARK: 'UARTParity'
    """
    Parity bit is always 1.
    """
    SPACE: 'UARTParity'
    """
    Parity bit is always 0.
    """


class UARTQueue:
    """Enum selecting which UART queue(s) to flush."""
    INPUT: 'UARTQueue'
    """
    The input (receive) queue.
    """
    OUTPUT: 'UARTQueue'
    """
    The output (transmit) queue.
    """
    BOTH: 'UARTQueue'
    """
    Both queues (Default).
    """


class UARTParityCheck:
    """Enum selecting how received bytes with parity errors are handled."""
    NONE: 'UARTParityCheck'
    """
    Ignores parity errors (Default).
    """
    STRIP: 'UARTParityCheck'
    """
    Removes bytes with parity errors from the input queue.
    """
    REPLACE: 'UARTParityCheck'
    """
    Replaces bytes with parity errors with a 0 byte.
    """
    MARK: 'UARTParityCheck'
    """
    Marks bytes with parity errors with a preceding 255 and 0 byte (real 255 bytes are doubled).
    """


class UARTManager:
    """
    UARTManager provides methods to communicate over serial (UART) ports.

    Each port is identified by its device path (e.g. "/dev/ttyUSB0"). Leaving port as None uses the primary UART on
    BCM GPIO 14 (TX) and 15 (RX). Multiple ports can be open at the same time.
    """

    def __init__(self) -> None:
        """Initializes a new UARTManager instance. All instances share the same open ports."""
        ...

    def open(self, port: Optional[str] = None, baud_rate: int = 115200, parity: UARTParity = UARTParity.NONE,
             data_bits: int = 8, stop_bits: int = 1) -> None:
        """
        Opens a UART port.

        :param port: Device path such as "/dev/ttyUSB0". None uses the primary UART (GPIO 14/15).
        :param baud_rate: The line speed (default 115200).
        :param parity: The parity mode (default NONE).
        :param data_bits: Data bits per character, 5-8 (default 8).
        :param stop_bits: Stop bits, 1 or 2 (default 1).
        """
        ...

    def close(self, port: Optional[str] = None) -> None:
        """
        Closes a UART port.

        :param port: The port to close (None for the primary UART).
        """
        ...

    def is_open(self, port: Optional[str] = None) -> bool:
        """
        Returns True if the given UART port is open.

        :param port: The port to check (None for the primary UART).
        """
        ...

    def write(self, data: bytes, port: Optional[str] = None) -> int:
        """
        Writes data to the port, blocking until all of it has been queued for transmission.

        :param data: The bytes to write.
        :param port: The port to write to (None for the primary UART).
        :return: The number of bytes written.
        """
        ...

    def read(self, length: int, timeout_ms: Optional[float] = None, port: Optional[str] = None) -> bytes:
        """
        Reads up to length bytes.

        - timeout_ms None (default): blocks until length bytes are received.
        - timeout_ms 0: returns immediately with whatever data is already waiting.
        - otherwise: returns once length bytes are received or the timeout elapses, whichever is first.

        Timeouts have a resolution of 0.1 seconds. Blocking reads can be interrupted with Ctrl+C.

        :param length: The maximum number of bytes to read.
        :param timeout_ms: The timeout in milliseconds.
        :param port: The port to read from (None for the primary UART).
        :return: The bytes read (may be fewer than length if the timeout elapsed).
        """
        ...

    def read_until(self, terminator: bytes = b"\n", max_length: Optional[int] = None,
                   timeout_ms: Optional[float] = None, port: Optional[str] = None) -> bytes:
        """
        Reads until terminator is received, max_length bytes are received, or timeout_ms elapses.
        Useful for line based protocols.

        :param terminator: The byte sequence to stop at (included in the result, default b"\\n").
        :param max_length: The maximum number of bytes to read (None for no limit).
        :param timeout_ms: The timeout in milliseconds (None to wait forever).
        :param port: The port to read from (None for the primary UART).
        :return: The bytes read.
        """
        ...

    def in_waiting(self, port: Optional[str] = None) -> int:
        """
        Returns the number of received bytes waiting to be read.

        :param port: The port (None for the primary UART).
        """
        ...

    def out_waiting(self, port: Optional[str] = None) -> int:
        """
        Returns the number of bytes waiting to be transmitted.

        :param port: The port (None for the primary UART).
        """
        ...

    def drain(self, port: Optional[str] = None) -> None:
        """
        Blocks until all queued output has been transmitted.

        :param port: The port (None for the primary UART).
        """
        ...

    def flush(self, queue: UARTQueue = UARTQueue.BOTH, port: Optional[str] = None) -> None:
        """
        Discards data in the input and/or output queue.

        :param queue: Which queue(s) to flush (default BOTH).
        :param port: The port (None for the primary UART).
        """
        ...

    def set_baud_rate(self, baud_rate: int, port: Optional[str] = None) -> None:
        """
        Sets the baud rate.

        :param baud_rate: The line speed.
        :param port: The port (None for the primary UART).
        """
        ...

    def get_baud_rate(self, port: Optional[str] = None) -> int:
        """
        Returns the baud rate.

        :param port: The port (None for the primary UART).
        """
        ...

    def set_parity(self, parity: UARTParity, port: Optional[str] = None) -> None:
        """
        Sets the parity mode.

        :param parity: The parity mode.
        :param port: The port (None for the primary UART).
        """
        ...

    def get_parity(self, port: Optional[str] = None) -> UARTParity:
        """
        Returns the parity mode.

        :param port: The port (None for the primary UART).
        """
        ...

    def set_data_bits(self, data_bits: int, port: Optional[str] = None) -> None:
        """
        Sets the number of data bits (5-8).

        :param data_bits: The number of data bits.
        :param port: The port (None for the primary UART).
        """
        ...

    def get_data_bits(self, port: Optional[str] = None) -> int:
        """
        Returns the number of data bits.

        :param port: The port (None for the primary UART).
        """
        ...

    def set_stop_bits(self, stop_bits: int, port: Optional[str] = None) -> None:
        """
        Sets the number of stop bits (1 or 2).

        :param stop_bits: The number of stop bits.
        :param port: The port (None for the primary UART).
        """
        ...

    def get_stop_bits(self, port: Optional[str] = None) -> int:
        """
        Returns the number of stop bits.

        :param port: The port (None for the primary UART).
        """
        ...

    def set_hardware_flow_control(self, enabled: bool, port: Optional[str] = None) -> None:
        """
        Enables or disables hardware (RTS/CTS) flow control.

        :param enabled: True to enable.
        :param port: The port (None for the primary UART).
        """
        ...

    def get_hardware_flow_control(self, port: Optional[str] = None) -> bool:
        """
        Returns True if hardware (RTS/CTS) flow control is enabled.

        :param port: The port (None for the primary UART).
        """
        ...

    def set_software_flow_control(self, enabled: bool, port: Optional[str] = None) -> None:
        """
        Enables or disables software (XON/XOFF) flow control.

        :param enabled: True to enable.
        :param port: The port (None for the primary UART).
        """
        ...

    def get_software_flow_control(self, port: Optional[str] = None) -> bool:
        """
        Returns True if software (XON/XOFF) flow control is enabled.

        :param port: The port (None for the primary UART).
        """
        ...

    def set_parity_check(self, parity_check: UARTParityCheck, port: Optional[str] = None) -> None:
        """
        Sets how received bytes with parity errors are handled.

        :param parity_check: The parity check mode.
        :param port: The port (None for the primary UART).
        """
        ...

    def get_parity_check(self, port: Optional[str] = None) -> UARTParityCheck:
        """
        Returns how received bytes with parity errors are handled.

        :param port: The port (None for the primary UART).
        """
        ...

    def get_status(self, port: Optional[str] = None) -> Dict[str, bool]:
        """
        Returns the state of the modem control signals with the keys rts, cts, dtr, dsr, dcd and ri.
        Not every signal is available on every port.

        :param port: The port (None for the primary UART).
        """
        ...

    def set_rts(self, rts: bool, port: Optional[str] = None) -> None:
        """
        Sets RTS to active (True) or inactive (False).

        :param rts: The RTS state.
        :param port: The port (None for the primary UART).
        """
        ...

    def set_dtr(self, dtr: bool, port: Optional[str] = None) -> None:
        """
        Sets DTR to active (True) or inactive (False). Not supported by the Raspberry Pi's UART peripherals, but
        available on many USB serial adapters.

        :param dtr: The DTR state.
        :param port: The port (None for the primary UART).
        """
        ...

    def send_stop(self, port: Optional[str] = None) -> None:
        """
        Asks the other device to pause transmitting (sends XOFF with software flow control, sets RTS inactive with
        hardware flow control).

        :param port: The port (None for the primary UART).
        """
        ...

    def send_start(self, port: Optional[str] = None) -> None:
        """
        Asks the other device to resume transmitting (sends XON with software flow control, sets RTS active with
        hardware flow control).

        :param port: The port (None for the primary UART).
        """
        ...

    def cleanup(self) -> None:
        """
        Closes all open UART ports.
        """
        ...
