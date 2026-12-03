from typing import Optional, List


class SPIMode:
    """Enum representing the SPI clock polarity (CPOL) and clock phase (CPHA) mode."""
    MODE0: 'SPIMode'
    """
    CPOL 0, CPHA 0. Clock idles low, data is sampled on the rising edge (Default).
    """
    MODE1: 'SPIMode'
    """
    CPOL 0, CPHA 1. Clock idles low, data is sampled on the falling edge.
    """
    MODE2: 'SPIMode'
    """
    CPOL 1, CPHA 0. Clock idles high, data is sampled on the falling edge.
    """
    MODE3: 'SPIMode'
    """
    CPOL 1, CPHA 1. Clock idles high, data is sampled on the rising edge.
    """


class SPIBitOrder:
    """Enum representing the order in which the bits of each word are shifted out."""
    MSB_FIRST: 'SPIBitOrder'
    """
    Most significant bit first (Default).
    """
    LSB_FIRST: 'SPIBitOrder'
    """
    Least significant bit first. Not supported by the Raspberry Pi SPI driver.
    """


class SPISlaveSelectPolarity:
    """Enum representing the active level of the slave select (chip select) line."""
    ACTIVE_LOW: 'SPISlaveSelectPolarity'
    """
    Slave select is active when low (Default).
    """
    ACTIVE_HIGH: 'SPISlaveSelectPolarity'
    """
    Slave select is active when high.
    """


class SPISegment:
    """
    One part of a multi-segment SPI transaction (see SPIManager.transfer_segments).

    - write only: set write_data.
    - read only: set read_length.
    - full duplex: set both (read_length must equal len(write_data)).
    """
    write_data: Optional[bytes]
    read_length: Optional[int]
    clock_speed_hz: int
    delay_us: int
    bits_per_word: int
    ss_change: bool

    def __init__(self, write_data: Optional[bytes] = None, read_length: Optional[int] = None, clock_speed_hz: int = 0,
                 delay_us: int = 0, bits_per_word: int = 0, ss_change: bool = False) -> None:
        """
        :param write_data: The bytes to send in this segment.
        :param read_length: The number of bytes to read in this segment.
        :param clock_speed_hz: Clock speed for this segment only (0 keeps the device setting).
        :param delay_us: Delay in microseconds after this segment.
        :param bits_per_word: Bits per word for this segment only (0 keeps the device setting).
        :param ss_change: Toggle slave select after this segment (or keep it active after the final segment).
        """
        ...


class SPIManager:
    """
    SPIManager provides methods to communicate with SPI devices.

    Each device is identified by its bus and slave select (chip select) line, so multiple devices can be open at the
    same time. Every method defaults to bus 0, slave select 0.
    """

    def __init__(self) -> None:
        """Initializes a new SPIManager instance. All instances share the same open devices."""
        ...

    def open(self, bus: int = 0, slave_select: int = 0, clock_speed_hz: int = 1_000_000,
             mode: SPIMode = SPIMode.MODE0) -> None:
        """
        Opens an SPI device.

        :param bus: The SPI bus (0-6, default 0).
        :param slave_select: The slave select / chip select line (0-15, default 0).
        :param clock_speed_hz: The clock speed in Hz (default 1 MHz).
        :param mode: The SPI mode (default MODE0).
        """
        ...

    def close(self, bus: int = 0, slave_select: int = 0) -> None:
        """
        Closes an SPI device.

        :param bus: The SPI bus.
        :param slave_select: The slave select line.
        """
        ...

    def is_open(self, bus: int = 0, slave_select: int = 0) -> bool:
        """
        Returns True if the given SPI device is open.

        :param bus: The SPI bus.
        :param slave_select: The slave select line.
        """
        ...

    def write(self, data: bytes, bus: int = 0, slave_select: int = 0) -> int:
        """
        Writes data to the device, ignoring any data received.

        :param data: The bytes to write.
        :param bus: The SPI bus.
        :param slave_select: The slave select line.
        :return: The number of bytes written.
        """
        ...

    def read(self, length: int, bus: int = 0, slave_select: int = 0) -> bytes:
        """
        Reads data from the device. A zero byte is sent for every byte read.

        :param length: The number of bytes to read.
        :param bus: The SPI bus.
        :param slave_select: The slave select line.
        :return: The bytes read.
        """
        ...

    def transfer(self, data: bytes, bus: int = 0, slave_select: int = 0) -> bytes:
        """
        Full-duplex transfer: sends data while simultaneously receiving the same number of bytes.

        :param data: The bytes to send.
        :param bus: The SPI bus.
        :param slave_select: The slave select line.
        :return: The bytes received.
        """
        ...

    def write_read(self, write_data: bytes, read_length: int, bus: int = 0, slave_select: int = 0) -> bytes:
        """
        Half-duplex transaction: writes write_data, then reads read_length bytes, keeping slave select active for the
        whole transaction.

        :param write_data: The bytes to write.
        :param read_length: The number of bytes to read after writing.
        :param bus: The SPI bus.
        :param slave_select: The slave select line.
        :return: The bytes read.
        """
        ...

    def set_clock_speed(self, clock_speed_hz: int, bus: int = 0, slave_select: int = 0) -> None:
        """
        Sets the clock speed.

        :param clock_speed_hz: The clock speed in Hz.
        :param bus: The SPI bus.
        :param slave_select: The slave select line.
        """
        ...

    def get_clock_speed(self, bus: int = 0, slave_select: int = 0) -> int:
        """
        Returns the clock speed in Hz.

        :param bus: The SPI bus.
        :param slave_select: The slave select line.
        """
        ...

    def set_mode(self, mode: SPIMode, bus: int = 0, slave_select: int = 0) -> None:
        """
        Sets the SPI mode.

        :param mode: The SPI mode.
        :param bus: The SPI bus.
        :param slave_select: The slave select line.
        """
        ...

    def get_mode(self, bus: int = 0, slave_select: int = 0) -> SPIMode:
        """
        Returns the SPI mode.

        :param bus: The SPI bus.
        :param slave_select: The slave select line.
        """
        ...

    def set_bit_order(self, bit_order: SPIBitOrder, bus: int = 0, slave_select: int = 0) -> None:
        """
        Sets the bit order. The Raspberry Pi SPI driver only supports MSB_FIRST.

        :param bit_order: The bit order.
        :param bus: The SPI bus.
        :param slave_select: The slave select line.
        """
        ...

    def get_bit_order(self, bus: int = 0, slave_select: int = 0) -> SPIBitOrder:
        """
        Returns the bit order.

        :param bus: The SPI bus.
        :param slave_select: The slave select line.
        """
        ...

    def set_bits_per_word(self, bits_per_word: int, bus: int = 0, slave_select: int = 0) -> None:
        """
        Sets the number of bits per word.

        :param bits_per_word: The number of bits per word.
        :param bus: The SPI bus.
        :param slave_select: The slave select line.
        """
        ...

    def get_bits_per_word(self, bus: int = 0, slave_select: int = 0) -> int:
        """
        Returns the number of bits per word.

        :param bus: The SPI bus.
        :param slave_select: The slave select line.
        """
        ...

    def set_ss_polarity(self, polarity: SPISlaveSelectPolarity, bus: int = 0, slave_select: int = 0) -> None:
        """
        Sets the slave select polarity.

        :param polarity: The slave select polarity.
        :param bus: The SPI bus.
        :param slave_select: The slave select line.
        """
        ...

    def get_ss_polarity(self, bus: int = 0, slave_select: int = 0) -> SPISlaveSelectPolarity:
        """
        Returns the slave select polarity.

        :param bus: The SPI bus.
        :param slave_select: The slave select line.
        """
        ...

    def transfer_segments(self, segments: List[SPISegment], bus: int = 0, slave_select: int = 0) -> List[bytes]:
        """
        Performs several segments in a single transaction. Slave select stays active between segments unless a
        segment sets ss_change.

        :param segments: The segments to transfer.
        :param bus: The SPI bus.
        :param slave_select: The slave select line.
        :return: The bytes read for each segment (empty bytes for write-only segments).
        """
        ...

    @staticmethod
    def reverse_bits(data: bytes) -> bytes:
        """
        Returns a copy of data with the bit order of every byte reversed. Useful for LSB-first devices, since the
        Raspberry Pi SPI driver only supports MSB_FIRST.

        :param data: The bytes to reverse.
        """
        ...

    def cleanup(self) -> None:
        """
        Closes all open SPI devices.
        """
        ...
